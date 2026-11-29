import sharp from 'sharp';
import { core, encode } from './rust-core.js';
import { createWorker, PSM } from 'tesseract.js';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  captureScreenRegion,
  getScreenCaptureSupport,
  pickScreenRegion,
  normalizeRegion
} from './screen-capture.js';

const __dirname = fileURLToPath(new URL('.', import.meta.url));
const rootDir = join(__dirname, '..');

let workerPromise = null;
let tesseractCachePath = join(rootDir, 'data', 'tesseract-cache');

export { pickScreenRegion, normalizeRegion };

export function setMenuMmrOcrCachePath(cachePath) {
  if (cachePath) tesseractCachePath = cachePath;
}

export function explainMenuOcrSkip(settings, gsi, dotaProcess, inFlight = false) {
  const support = getScreenCaptureSupport();
  if (!support.supported) return support.reason || 'screen capture is not available';
  if (inFlight) return 'previous OCR run still in progress';
  if (!settings?.menuMmrOcrEnabled) return 'OCR disabled in settings';
  if (!settings?.menuMmrOcrRegion) return 'OCR region is not set';
  if (!isDotaMainMenu(gsi, dotaProcess)) {
    return [
      'not in Dota main menu',
      `dotaProcess=${dotaProcess?.running === true}`,
      `gameState=${String(gsi?.gameState || '-')}`,
      `queueSearch=${Boolean(gsi?.queueSearchSignal)}`,
      `inGameScreen=${Boolean(gsi?.inGameScreen)}`,
      `playerActivity=${String(gsi?.playerActivity || '-')}`,
      `gsiConnected=${Boolean(gsi?.connected)}`
    ].join(' | ');
  }
  return null;
}

export function isDotaMainMenu(gsi, dotaProcess) {
  return core.main_menu(encode(gsi), encode(dotaProcess));
}

export function parseMmrFromOcrText(text) {
  return core.mmr(String(text || '')) ?? null;
}

const ocrUpscaleFactor = 3;

const ocrPreprocessPresets = {
  bright: {
    modulate: { brightness: 1.05 },
    linear: [1.1, -10],
    threshold: 125
  },
  dim: {
    modulate: { brightness: 1.9 },
    linear: [2.2, -90],
    threshold: 55
  }
};

export async function buildOcrImageBuffer(imageBuffer, region, preset = 'bright') {
  const normalized = normalizeRegion(region);
  if (!normalized) throw new Error('Invalid screen region');

  const options = ocrPreprocessPresets[preset] || ocrPreprocessPresets.bright;
  let pipeline = sharp(imageBuffer)
    .resize({
      width: Math.max(normalized.width * ocrUpscaleFactor, 60),
      height: Math.max(normalized.height * ocrUpscaleFactor, 30),
      kernel: sharp.kernel.lanczos3
    })
    .greyscale()
    .normalize();

  if (options.modulate) {
    pipeline = pipeline.modulate(options.modulate);
  }

  return pipeline
    .linear(options.linear[0], options.linear[1])
    .threshold(options.threshold)
    .png()
    .toBuffer();
}

async function recognizeProcessedImage(worker, imageBuffer) {
  const { data } = await worker.recognize(imageBuffer);
  return {
    rawText: String(data?.text || '').trim(),
    confidence: Number(data?.confidence)
  };
}

export function selectMenuMmrOcrResult(brightResult = {}, dimResult = {}) {
  return JSON.parse(core.select_mmr(encode(brightResult), encode(dimResult)));
}

export async function recognizeMenuMmr(region) {
  const normalized = normalizeRegion(region);
  if (!normalized) return null;

  const imageBuffer = await captureScreenRegion(normalized);
  const [brightBuffer, dimBuffer] = await Promise.all([
    buildOcrImageBuffer(imageBuffer, normalized, 'bright'),
    buildOcrImageBuffer(imageBuffer, normalized, 'dim')
  ]);

  const worker = await getWorker();
  const [brightResult, dimResult] = await Promise.all([
    recognizeProcessedImage(worker, brightBuffer),
    recognizeProcessedImage(worker, dimBuffer)
  ]);

  return selectMenuMmrOcrResult(brightResult, dimResult);
}

async function getWorker() {
  if (!workerPromise) {
    const pending = (async () => {
      let worker = null;
      try {
        worker = await createWorker('eng+rus', 1, {
          cachePath: tesseractCachePath
        });
        await worker.setParameters({
          tessedit_pageseg_mode: String(PSM.SINGLE_BLOCK)
        });
        return worker;
      } catch (error) {
        await worker?.terminate?.().catch(() => {});
        throw error;
      }
    })();
    workerPromise = pending;
    pending.catch(() => {
      if (workerPromise === pending) workerPromise = null;
    });
  }
  return workerPromise;
}
