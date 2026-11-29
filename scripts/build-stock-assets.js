// Rebuild the bundled OBS mask artwork exclusively from the checked-in game assets.
import { readFile, writeFile, mkdir } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import sharp from 'sharp';

const assetDir = fileURLToPath(new URL('../public/default-assets/', import.meta.url));
const outputDir = join(assetDir, 'generated');
const clampInt = (value, min, max) => Math.max(min, Math.min(max, value));
await mkdir(outputDir, { recursive: true });
await rebuildMinimapAssets();

async function rebuildMinimapAssets() {
  await writeFile(join(outputDir, 'ward-eye-green.png'), await makeDotaMinimapIcon(join(assetDir, 'ward-eye.png'), 64, 36));
  await writeFile(join(outputDir, 'sentry-eye-green.png'), await makeDotaMinimapIcon(join(assetDir, 'sentry-eye.png'), 64, 36));
  await writeFile(join(outputDir, 'minimap-wards.png'), await generateMinimapWardsPng());
  for (const style of ['realistic', 'simple', 'empty']) {
    await writeFile(join(outputDir, `fake-minimap-vision-${style}.png`), await generateFakeMinimapVisionPng(style));
  }
}

async function generateMinimapWardsPng() {
  const points = minimapWardPoints();
  const sentryPoints = points.filter((_, index) => index % 4 === 1 || index % 7 === 0);
  const observerPoints = points.filter((point) => !sentryPoints.includes(point));
  const vision = observerPoints.map(([x, y]) => `<circle cx="${x}" cy="${y}" r="38" fill="#c9ffd4" opacity="0.14"/>`).join('');
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">
    <rect width="512" height="512" fill="transparent"/>
    ${vision}
  </svg>`;
  const base = sharp(Buffer.from(svg)).png({ compressionLevel: 9, adaptiveFiltering: true });
  const wardIcon = await makeDotaMinimapIcon(join(assetDir, 'ward-eye.png'), 24, 14);
  const sentryIcon = await makeDotaMinimapIcon(join(assetDir, 'sentry-eye.png'), 24, 14);
  const observerComposites = observerPoints.map(([x, y], index) => ({
    input: wardIcon,
    left: Math.max(0, Math.round(x - 12 + (index % 3) - 1)),
    top: Math.max(0, Math.round(y - 7 + (index % 2)))
  }));
  const sentryComposites = sentryPoints.map(([x, y], index) => ({
    input: sentryIcon,
    left: Math.max(0, Math.round(x - 12 + (index % 3) - 1)),
    top: Math.max(0, Math.round(y - 7 + (index % 2)))
  }));
  return base.composite([...observerComposites, ...sentryComposites]).toBuffer();
}

async function generateFakeMinimapVisionPng(style = 'realistic') {
  const basePath = style === 'simple'
    ? join(assetDir, 'minimap-base-simple.png')
    : join(assetDir, 'minimap-base-realistic.png');
  let baseBuffer;
  if (style !== 'empty') {
    baseBuffer = await readFile(basePath);
  }

  const baseLayer = style === 'empty' ? null : await makeTransparentMinimapBase(baseBuffer, style);
  const wardIcon = await makeDotaMinimapIcon(join(assetDir, 'ward-eye.png'), 25, 15);
  const sentryIcon = await makeDotaMinimapIcon(join(assetDir, 'sentry-eye.png'), 23, 14);
  const points = minimapWardPoints();
  const sentryPoints = points.filter((_, index) => index % 4 === 1 || index % 7 === 0);
  const observerPoints = points.filter((point) => !sentryPoints.includes(point));

  const glowSvg = `<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">
    <rect width="512" height="512" fill="transparent"/>
    ${observerPoints.map(([x, y]) => `<radialGradient id="g${x}_${y}" cx="50%" cy="50%" r="50%">
      <stop offset="0%" stop-color="#d6ffe3" stop-opacity="${style === 'empty' ? '0.22' : '0.18'}"/>
      <stop offset="45%" stop-color="#a8f5d7" stop-opacity="${style === 'empty' ? '0.11' : '0.085'}"/>
      <stop offset="100%" stop-color="#78cfc2" stop-opacity="0"/>
    </radialGradient><circle cx="${x}" cy="${y}" r="${style === 'empty' ? 30 : 27}" fill="url(#g${x}_${y})"/>`).join('')}
  </svg>`;

  const glows = await sharp(Buffer.from(glowSvg))
    .png({ compressionLevel: 9, adaptiveFiltering: true })
    .toBuffer();
  const observerComposites = observerPoints.map(([x, y], index) => ({
    input: wardIcon,
    left: clampInt(Math.round(x - 12 + (index % 3) - 1), 0, 487),
    top: clampInt(Math.round(y - 7 + (index % 2)), 0, 497)
  }));
  const sentryComposites = sentryPoints.map(([x, y], index) => ({
    input: sentryIcon,
    left: clampInt(Math.round(x - 11 + (index % 3) - 1), 0, 489),
    top: clampInt(Math.round(y - 7 + (index % 2)), 0, 498)
  }));

  return sharp({
    create: {
      width: 512,
      height: 512,
      channels: 4,
      background: { r: 0, g: 0, b: 0, alpha: 0 }
    }
  })
    .composite([
      ...(baseLayer ? [{ input: baseLayer, left: 0, top: 0 }] : []),
      { input: glows, left: 0, top: 0 },
      ...observerComposites,
      ...sentryComposites
    ])
    .png({ compressionLevel: 9, adaptiveFiltering: true })
    .toBuffer();
}

function minimapWardPoints() {
  return [
    [42, 34], [102, 42], [172, 30], [248, 48], [328, 36], [414, 42], [474, 58],
    [56, 92], [132, 82], [218, 104], [304, 88], [386, 96], [456, 126],
    [40, 164], [104, 150], [186, 166], [272, 150], [350, 174], [438, 162],
    [74, 232], [150, 218], [236, 238], [318, 222], [404, 234], [468, 252],
    [48, 312], [126, 292], [212, 312], [294, 300], [382, 316], [454, 294],
    [72, 378], [156, 362], [242, 382], [326, 362], [410, 386], [470, 360],
    [48, 448], [132, 430], [222, 454], [312, 434], [402, 450], [468, 430],
    [88, 52], [272, 36], [372, 58],
    [82, 126], [252, 116], [420, 118],
    [144, 190], [224, 194], [384, 198],
    [108, 258], [278, 264], [430, 276],
    [172, 336], [344, 338],
    [94, 404], [270, 414], [438, 408]
  ];
}

async function makeTransparentMinimapBase(buffer, style) {
  const { data, info } = await sharp(buffer)
    .resize(512, 512, { fit: 'fill', kernel: sharp.kernel.lanczos3 })
    .modulate({
      brightness: style === 'simple' ? 0.86 : 0.9,
      saturation: style === 'simple' ? 0.48 : 0.72
    })
    .tint({ r: 150, g: 200, b: 202 })
    .raw()
    .ensureAlpha()
    .toBuffer({ resolveWithObject: true });

  for (let offset = 0; offset < data.length; offset += 4) {
    const r = data[offset];
    const g = data[offset + 1];
    const b = data[offset + 2];
    const brightness = (r + g + b) / 3;
    const darkCutoff = Math.max(0, Math.min(1, (brightness - 16) / 36));
    const alpha = Math.round((style === 'simple' ? 150 : 178) * darkCutoff);
    data[offset] = Math.min(255, Math.round(r * 1.08 + 8));
    data[offset + 1] = Math.min(255, Math.round(g * 1.08 + 10));
    data[offset + 2] = Math.min(255, Math.round(b * 1.08 + 12));
    data[offset + 3] = alpha;
  }

  return sharp(data, { raw: { width: info.width, height: info.height, channels: 4 } })
    .png({ compressionLevel: 9, adaptiveFiltering: true })
    .toBuffer();
}

async function makeDotaMinimapIcon(path, width, height) {
  const { data, info } = await sharp(await readFile(path))
    .resize({ width, height, fit: 'contain', background: { r: 0, g: 0, b: 0, alpha: 0 } })
    .raw()
    .ensureAlpha()
    .toBuffer({ resolveWithObject: true });

  for (let offset = 0; offset < data.length; offset += 4) {
    const alpha = data[offset + 3];
    if (alpha < 8) {
      data[offset] = 0;
      data[offset + 1] = 0;
      data[offset + 2] = 0;
      data[offset + 3] = 0;
      continue;
    }

    const brightness = (data[offset] + data[offset + 1] + data[offset + 2]) / 3;
    if (brightness > 70) {
      const strength = Math.min(1, Math.max(0.35, (brightness - 70) / 185));
      data[offset] = Math.round(24 + 18 * strength);
      data[offset + 1] = Math.round(205 + 50 * strength);
      data[offset + 2] = Math.round(18 + 20 * strength);
    } else {
      data[offset] = 0;
      data[offset + 1] = 13;
      data[offset + 2] = 3;
    }
  }

  return sharp(data, { raw: { width: info.width, height: info.height, channels: 4 } })
    .png()
    .toBuffer();
}
