#!/usr/bin/env python3
"""Qualify permanent delete of a built omg on one filesystem, with throwaway files only.

    python3 scripts/qualify-delete.py --binary PATH [--root DIR] [--report FILE]

Each scenario makes a fresh home and state folder under DIR (default: the system temp folder),
scans it, uses the loopback Web API or drives a terminal (a PTY on Linux and macOS, ConPTY on Windows,
which needs `pip install pywinpty==2.0.15`) and checks what is left on disk. omg only ever sees
the throwaway home: HOME (USERPROFILE and LOCALAPPDATA on Windows) points at it for omg alone.
Put DIR on the filesystem being qualified, for example a mounted image from scripts/fs-sandbox.sh.
Prints PASS, SKIP or FAIL per scenario and exits 1 if any failed; --report also writes them as JSON.
"""
import argparse
import hashlib
import http.client
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tests"))

WINDOWS = os.name == "nt"
if WINDOWS:
    from test_terminal_windows import Interface as _Interface
else:
    from test_terminal import Interface as _Interface

DOWN, ESC, ENTER = "\x1b[B", "\x1b", "\r"
MB = 1 << 20


class Interface(_Interface):
    def send(self, keys):
        super().send(keys if WINDOWS else keys.encode())

    def quit(self):
        self.send("q")
        if WINDOWS:
            return self.wait() == 0
        try:
            return self.process.wait(timeout=15) == 0
        except subprocess.TimeoutExpired:
            return False


def filesystem(path):
    path = str(Path(path).resolve())
    try:
        if WINDOWS:
            drive = path[0]
            out = subprocess.run(
                ["powershell", "-NoProfile", "-Command", f"(Get-Volume -DriveLetter {drive}).FileSystemType"],
                capture_output=True, text=True, timeout=30,
            ).stdout
            return out.strip() or "unknown"
        if sys.platform == "darwin":
            best = ("", "unknown")
            for line in subprocess.run(["/sbin/mount"], capture_output=True, text=True).stdout.splitlines():
                if " on " not in line or " (" not in line:
                    continue
                point = line.split(" on ", 1)[1].split(" (", 1)[0]
                kind = line.rsplit(" (", 1)[1].split(",", 1)[0].rstrip(")")
                if (path == point or path.startswith(point.rstrip("/") + "/")) and len(point) > len(best[0]):
                    best = (point, kind)
            return best[1]
        # stat reports ext4 as ext2/ext3, which is insufficient for the support matrix.
        if shutil.which("findmnt"):
            kind = subprocess.run(["findmnt", "-n", "-o", "FSTYPE", "-T", path], capture_output=True, text=True)
            if kind.returncode == 0 and kind.stdout.strip():
                return kind.stdout.strip()
        return subprocess.run(["stat", "-f", "-c", "%T", path], capture_output=True, text=True).stdout.strip()
    except (OSError, subprocess.SubprocessError):
        return "unknown"


def select(ui, name):
    """Move the cursor to the row named `name` in the folder listing."""
    def named(line):
        return re.search(rf"  {re.escape(name)}(/|\s|$)", line.rstrip()) is not None

    deadline = time.monotonic() + 15
    while not any(named(line) for line in ui.screen.text().splitlines()) and time.monotonic() < deadline:
        ui.settle(0.2)
    ui.settle(0.5)
    lines = ui.screen.text().splitlines()
    cursor = next((i for i, line in enumerate(lines) if line.lstrip().startswith("❯")), None)
    row = next((i for i, line in enumerate(lines) if cursor is not None and i >= cursor and named(line)), None)
    if row is None:
        raise AssertionError(f"no row named {name}")
    for _ in range(row - cursor):
        ui.send(DOWN)
        ui.settle(0.2)


class Run:
    def __init__(self, binary, root):
        self.binary, self.root = binary, root
        self.results = []

    def home(self):
        base = Path(tempfile.mkdtemp(prefix="omg-qualify-", dir=self.root)).resolve()
        home, state = base / "home", base / "state"
        (home / "q").mkdir(parents=True)
        if not WINDOWS:
            state.mkdir(mode=0o700)
        if WINDOWS:
            env = dict(os.environ, USERPROFILE=str(home), LOCALAPPDATA=str(home / "AppData" / "Local"))
        else:
            env = dict(os.environ, HOME=str(home), XDG_CONFIG_HOME=str(base / "config"), TERM="xterm-256color")
        return base, home, state, env

    def omg(self, state, env, *args):
        return subprocess.run([str(self.binary), "--state-dir", str(state), *args], capture_output=True, text=True, env=env)

    def scan(self, home, state, env):
        scan = self.omg(state, env, "scan", "--root", str(home), "--no-suggest")
        if scan.returncode != 0 or '"state": "complete"' not in scan.stdout:
            raise AssertionError(f"scan failed: {scan.stdout}{scan.stderr}")

    def open(self, home, state, env, name):
        self.scan(home, state, env)
        ui = Interface(self.binary, state, env)
        try:
            ui.send("2")
            select(ui, "q")
            ui.send(ENTER)
            if not ui.until("~ › q"):
                raise AssertionError(ui.screen.text())
            select(ui, name)
        except Exception:
            ui.close()
            raise
        return ui

    def scenario(self, name, body):
        base, home, state, env = self.home()
        started = time.monotonic()
        ui = None
        try:
            ui, ok, note = body(base, home, state, env)
            if ok and ui:
                if ui.quit():
                    self.scan(home, state, env)
                else:
                    ok, note = False, "the interface did not quit cleanly"
            screen = ui.screen.text() if ui and not ok else ""
        except Exception as error:  # a failed step is a failed scenario, not a crash of the run
            ok, note, screen = False, f"{type(error).__name__}: {error}", ui.screen.text() if ui else ""
        finally:
            if ui:
                ui.close()
            shutil.rmtree(base, ignore_errors=True)
        self.results.append({"scenario": name, "pass": ok, "note": note, "seconds": round(time.monotonic() - started, 1)})
        print(("PASS " if ok else "FAIL ") + name + (f": {note}" if note else ""), flush=True)
        if screen:
            print(screen, flush=True)

    def confirm(self, ui):
        ui.send("d")
        if not ui.until("Are you sure?"):
            return False
        ui.send("2")
        return ui.until("Deleted ") or ui.until("skipped", 5)


def cancel_keeps_the_file(run):
    def body(base, home, state, env):
        big, small = home / "q/big.bin", home / "q/small.txt"
        big.write_bytes(b"x" * (3 * MB))
        small.write_text("keep")
        ui = run.open(home, state, env, "big.bin")
        ui.send("d")
        asked = ui.until("Are you sure?") and "big.bin" in ui.screen.text()
        ui.send(ESC)
        said = ui.until("Nothing was deleted")
        ui.settle()
        ok = asked and said and "Nothing was deleted" in ui.screen.text() and big.stat().st_size == 3 * MB
        return ui, ok, "" if ok else f"asked={asked} said={said} exists={big.exists()}"
    run.scenario("Cancel keeps the file", body)


def confirm_deletes_only_that_file(run):
    def body(base, home, state, env):
        big, small, outside = home / "q/big.bin", home / "q/small.txt", base / "outside.txt"
        big.write_bytes(b"x" * (3 * MB))
        small.write_text("keep")
        outside.write_text("outside")
        ui = run.open(home, state, env, "big.bin")
        deleted = run.confirm(ui) and "Deleted 1 item" in ui.screen.text()
        ok = deleted and not big.exists() and small.read_text() == "keep" and outside.read_text() == "outside"
        return ui, ok, "" if ok else f"deleted={deleted} big_exists={big.exists()}"
    run.scenario("Confirm deletes exactly the confirmed file", body)


def protected_file_is_refused(run):
    def body(base, home, state, env):
        key, small = home / "q/id.pem", home / "q/small.txt"
        key.write_bytes(b"k" * (3 * MB))
        small.write_text("keep")
        ui = run.open(home, state, env, "id.pem")
        ui.send("d")
        refused = ui.until("cannot add to OMG Trash")
        ok = refused and "Yes, delete permanently" not in ui.screen.text() and key.stat().st_size == 3 * MB
        return ui, ok, "" if ok else f"refused={refused} exists={key.exists()}"
    run.scenario("A credential file is refused without a question", body)


def folder_tree_is_deleted_whole(run):
    def body(base, home, state, env):
        tree, small = home / "q/tree", home / "q/small.txt"
        for i in range(20):
            folder = tree / f"d{i}" / "inner"
            folder.mkdir(parents=True)
            for j in range(10):
                (folder / f"f{j}.bin").write_bytes(b"t" * 16384)
        small.write_text("keep")
        ui = run.open(home, state, env, "tree")
        deleted = run.confirm(ui) and "Deleted 1 item" in ui.screen.text()
        ok = deleted and not tree.exists() and small.read_text() == "keep"
        return ui, ok, "" if ok else f"deleted={deleted} tree_exists={tree.exists()}"
    run.scenario("A folder of 220 items is deleted whole and nothing beside it", body)


def link_inside_is_not_followed(run):
    probe = Path(tempfile.mkdtemp(dir=run.root))
    try:
        os.symlink(probe / "nothing", probe / "link")
        can_link = True
    except OSError:
        can_link = False
    finally:
        shutil.rmtree(probe, ignore_errors=True)
    if not can_link:
        run.results.append({"scenario": "A link inside a deleted folder is not followed", "pass": None, "note": "skipped: this account cannot create symbolic links"})
        print("SKIP A link inside a deleted folder is not followed: this account cannot create symbolic links")
        return

    def body(base, home, state, env):
        tree, outside = home / "q/tree", base / "outside"
        tree.mkdir()
        (tree / "data.bin").write_bytes(b"x" * (3 * MB))
        outside.mkdir()
        (outside / "precious.txt").write_text("precious")
        os.symlink(outside, tree / "to-outside", target_is_directory=True)
        os.symlink(outside / "precious.txt", tree / "to-precious")
        ui = run.open(home, state, env, "tree")
        ui.send("d")
        asked = ui.until("Are you sure?") or ui.until("cannot add to OMG Trash", 3)
        if "Are you sure?" in ui.screen.text():
            ui.send("2")
            ui.until("Deleted ") or ui.until("skipped", 5)
        intact = (outside / "precious.txt").read_text() == "precious"
        outcome = "deleted" if not tree.exists() else "kept"
        note = f"folder {outcome}; the link targets outside home are intact" if intact else "a link target was changed"
        return ui, asked and intact, note
    run.scenario("A link inside a deleted folder is not followed", body)


def hard_link_keeps_the_other_name(run):
    def body(base, home, state, env):
        big, other = home / "q/big.bin", home / "other/big-link.bin"
        big.write_bytes(b"h" * (3 * MB))
        other.parent.mkdir()
        os.link(big, other)
        ui = run.open(home, state, env, "big.bin")
        deleted = run.confirm(ui) and "Deleted 1 item" in ui.screen.text()
        ok = deleted and not big.exists() and other.stat().st_size == 3 * MB and other.read_bytes()[:1] == b"h"
        return ui, ok, "" if ok else f"deleted={deleted} other_exists={other.exists()}"
    run.scenario("Deleting one hard link keeps the other name and its data", body)


def replaced_after_the_question_is_skipped(run):
    def body(base, home, state, env):
        big = home / "q/big.bin"
        big.write_bytes(b"x" * (3 * MB))
        ui = run.open(home, state, env, "big.bin")
        ui.send("d")
        asked = ui.until("Are you sure?")
        big.unlink()
        time.sleep(1.1)
        big.write_bytes(b"n" * (3 * MB))
        ui.send("2")
        ui.until("skipped") or ui.until("Deleted ", 5)
        text = ui.screen.text()
        kept = big.exists() and big.read_bytes()[:1] == b"n"
        ok = asked and kept and "skipped" in text
        return ui, ok, "" if ok else f"asked={asked} new_file_kept={kept}"
    run.scenario("A file replaced after the question is skipped, not deleted", body)


def web_review(run, scan_only=False):
    def body(base, home, state, env):
        target, sibling = home / "q/target.bin", home / "q/keep.bin"
        target.write_bytes(b"review")
        sibling.write_bytes(b"keep")
        run.scan(home, state, env)
        command = [str(run.binary), "--state-dir", str(state), "web", "--no-open"]
        with subprocess.Popen(command, env=env, stdout=subprocess.PIPE, text=True) as process:
            try:
                link = re.fullmatch(r"omg web: http://127[.]0[.]0[.]1:(\d+)/#([a-f0-9]+)", process.stdout.readline().strip())
                if not link:
                    raise AssertionError("missing Web sign-in link")
                port, code = link.groups()
                headers = {"Origin": f"http://127.0.0.1:{port}", "Sec-Fetch-Site": "same-origin",
                           "Content-Type": "application/json"}

                def api(route, data=None, expected=200):
                    conn = http.client.HTTPConnection("127.0.0.1", int(port), timeout=15)
                    try:
                        conn.request("GET" if data is None else "POST", "/api/" + route,
                                     None if data is None else json.dumps(data), headers)
                        response = conn.getresponse()
                        if response.status != expected:
                            raise AssertionError(f"{route} returned {response.status}")
                        return json.load(response)
                    finally:
                        conn.close()

                headers["Authorization"] = "Bearer " + api("session", {"code": code})["token"]
                item = {"p": b"q/target.bin".hex(), "bytes": target.stat().st_size}
                if scan_only:
                    refusal = api("delete/prepare", item, expected=400)
                    if "permanent deletion is not available" not in refusal["error"]:
                        raise AssertionError("expected a filesystem refusal")
                    api("stop", {})
                    process.wait(timeout=10)
                    ok = process.returncode == 0 and target.read_bytes() == b"review" and sibling.read_bytes() == b"keep"
                    return None, ok, "" if ok else "unexpected exit or file change"
                api("trash/add", item)
                saved = api("summary")["marked"]
                if [row["p"] for row in saved] != [item["p"]]:
                    raise AssertionError("unexpected saved items")
                for action in ("cancel", "confirm"):
                    plan = api("delete/prepare", item)
                    if plan["count"] != 1:
                        raise AssertionError("expected one reviewed item")
                    api("delete/" + action, {"fingerprint": plan["fingerprint"]})
                    if action == "cancel":
                        if target.read_bytes() != b"review" or api("summary")["marked"] != saved:
                            raise AssertionError("cancel changed the file or saved entry")
                api("scan", {"full": True})
                deadline = time.monotonic() + 30
                while (status := api("scan"))["running"] and time.monotonic() < deadline:
                    time.sleep(0.1)
                if status.get("state") != "complete" or api("summary")["marked"]:
                    raise AssertionError("rescan failed or saved entry remains")
                api("stop", {})
                process.wait(timeout=10)
            finally:
                if process.poll() is None:
                    process.kill()
        ok = process.returncode == 0 and not target.exists() and sibling.read_bytes() == b"keep"
        return None, ok, "" if ok else "unexpected exit or file scope"
    name = "XFS scan succeeds and delete preparation is refused" if scan_only else (
        "Web API cancel preserves a saved item, confirm removes only it and rescan completes")
    run.scenario(name, body)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--binary", required=True, type=Path, help="the omg binary to qualify")
    parser.add_argument("--root", type=Path, default=Path(tempfile.gettempdir()), help="a folder on the filesystem to qualify")
    parser.add_argument("--report", type=Path, help="also write the results to this JSON file")
    args = parser.parse_args()
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    binary, root = args.binary.resolve(), args.root.resolve()
    if any((ancestor / ".git").exists() for ancestor in [root, *root.parents]):
        sys.exit(f"{root} is inside a Git repository, where omg refuses to delete; use a folder outside one")
    version = subprocess.run([str(binary), "--version"], capture_output=True, text=True).stdout.strip()
    probe = Path(tempfile.mkdtemp(dir=root))
    doctor = subprocess.run([str(binary), "--state-dir", str(probe / "s"), "doctor"], capture_output=True, text=True).stdout
    shutil.rmtree(probe, ignore_errors=True)
    delete = next((line.split(":", 1)[1].strip() for line in doctor.splitlines() if line.startswith("permanent delete:")), "unknown")
    fs = filesystem(root)
    system = f"{platform.system()} {platform.release()} {platform.machine()}"
    print(f"{version} on {system}, filesystem {fs} at {root}, permanent delete: {delete}", flush=True)
    if delete in ("unknown", "unsupported"):
        sys.exit("this build or filesystem offers no permanent delete")
    run = Run(binary, root)
    scenarios = (
        cancel_keeps_the_file,
        confirm_deletes_only_that_file,
        protected_file_is_refused,
        folder_tree_is_deleted_whole,
        link_inside_is_not_followed,
        hard_link_keeps_the_other_name,
        replaced_after_the_question_is_skipped,
    )
    if fs == "xfs":
        web_review(run, scan_only=True)
    else:
        for scenario in scenarios:
            scenario(run)
        web_review(run)
    failed = [r for r in run.results if r["pass"] is False]
    skipped = sum(r["pass"] is None for r in run.results)
    passed = len(run.results) - len(failed) - skipped
    print(f"{passed} passed, {skipped} skipped, {len(failed)} failed")
    if args.report:
        args.report.write_text(json.dumps({
            "sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
            "passed": passed, "skipped": skipped, "failed": len(failed),
            "binary": version, "system": system, "filesystem": fs,
            "permanent_delete": delete, "results": run.results,
        }, indent=2) + "\n")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
