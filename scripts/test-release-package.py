"""Exercise an extracted distribution with disposable v1.5 settings and a synthetic GSI packet."""
from contextlib import contextmanager
import json
import os
from pathlib import Path
import secrets
import socket
import subprocess
import sys
import tempfile
import time
from urllib.request import Request, urlopen

ROOT = Path(__file__).resolve().parents[1]


def request(base, route, payload=None):
    body = None if payload is None else json.dumps(payload).encode()
    req = Request(base + route, data=body, headers={"Content-Type": "application/json"})
    with urlopen(req, timeout=5) as response:
        return response.read()


@contextmanager
def server(binary, temp, port):
    env = dict(os.environ, PORT=str(port), DOTASTREAMKIT_DATA_DIR=str(temp / "data"),
               DOTASTREAMKIT_SKIP_LEGACY_DATA="1", DOTASTREAMKIT_SKIP_RANK_LOOKUPS="1",
               DOTASTREAMKIT_SKIP_UPDATE_CHECK="1")
    env.pop("DOTASTREAMKIT_APP_ROOT", None)
    base = f"http://127.0.0.1:{port}"
    with (temp / "server.log").open("ab") as log:
        child = subprocess.Popen([binary], cwd=temp, env=env, stdout=log, stderr=log)
        try:
            for _ in range(120):
                if child.poll() is not None:
                    raise RuntimeError((temp / "server.log").read_text(errors="replace"))
                try:
                    request(base, "/api/state")
                    break
                except OSError:
                    time.sleep(0.1)
            else:
                raise RuntimeError("Packaged server did not become ready")
            yield base
        finally:
            if child.poll() is None:
                child.terminate()
            try:
                child.wait(timeout=10)
            except subprocess.TimeoutExpired:
                child.kill()
                child.wait()


def main():
    binary = Path(sys.argv[1]).resolve(strict=True)
    version = json.loads((ROOT / "package.json").read_text())["version"]
    assert subprocess.check_output([binary, "--version"], text=True).strip() == f"DotaStreamKit {version}"
    token = secrets.token_hex(32)
    with tempfile.TemporaryDirectory() as tmp:
        temp = Path(tmp)
        data = temp / "data"
        data.mkdir()
        (data / "config.json").write_text(json.dumps({"dota":{"gsiToken":token}, "ui":{"language":"ru"},
                                                   "updates":{"autoInstall":False,"autoCheck":False}}))
        (data / "state.json").write_text(json.dumps({"streamerStats":{"wins":7,"losses":3}}))
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            port = sock.getsockname()[1]
        with server(binary, temp, port) as base:
            snap = json.loads(request(base, "/api/state"))
            assert snap["version"] == version
            assert snap["config"]["ui"]["language"] == "ru" and snap["state"]["streamerStats"]["wins"] == 7
            for path in ["index.html","overlay.html","app.js","overlay.js",
                         "wasm/dota_dashboard_bg.wasm","wasm/dota_overlay_bg.wasm"]:
                route = "/" if path == "index.html" else "/" + path
                assert request(base, route) == (ROOT / "public" / path).read_bytes(), path
            request(base, "/gsi/dota2", {"auth":{"token":token},"map":{"game_state":"DOTA_GAMERULES_STATE_GAME_IN_PROGRESS","matchid":"847"},"hero":{"id":14}})
            assert json.loads(request(base, "/api/state"))["state"]["gsi"]["heroName"] == "Pudge"
            # A winner on the scoreboard must not award a 50-second game.
            request(base, "/api/protection", {"matchIntel":{"showStreamerStats":True}})
            request(base, "/gsi/dota2", {"auth":{"token":token},
                "map":{"game_state":"POST_GAME","matchid":"847","clock_time":50,"win_team":"radiant","match_outcome":65},
                "player":{"activity":"playing","team_name":"radiant"}})
            state = json.loads(request(base, "/api/state"))["state"]
            assert state["gsi"]["lifecycleSeed"]["matchEvidence"]["unscored"] is True
            assert state["streamerStats"]["wins"] == 7
            request(base, "/api/config", {"ui":{"language":"en"}})
        with server(binary, temp, port) as base:
            restored = json.loads(request(base, "/api/state"))
            assert restored["config"]["ui"]["language"] == "en"
            assert restored["state"]["streamerStats"]["wins"] == 7
    print(f"Packaged {version}: version, both browser modules, GSI, upgrade fixtures and restart passed.")


if __name__ == "__main__":
    main()
