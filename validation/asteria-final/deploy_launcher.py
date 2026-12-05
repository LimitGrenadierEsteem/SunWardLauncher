"""Back up and replace only the game-directory launcher after reviewed QA and resource checks."""
from pathlib import Path
import datetime
import json
import os
import re
import shutil
import uuid
from common import check_resources, digest, emit, parser, prepare, running_executable, write_json


def main():
    p = parser(__doc__)
    p.add_argument("--qa-report", type=Path, required=True)
    p.add_argument("--expected-installed-sha", required=True)
    p.add_argument("--visual-review-complete", action="store_true", required=True)
    args = prepare(p.parse_args(), "deploy")
    if not re.fullmatch(r"[0-9a-fA-F]{64}", args.expected_installed_sha):
        raise ValueError("Expected installed hash must be SHA256.")
    source = (args.repo / "launcher/target/release/PlayGTAVI.exe").resolve()
    target = (args.game_dir / "PlayGTAVI.exe").resolve()
    if source == target:
        raise ValueError("The build output and installed launcher must be different files.")
    qa = json.loads(args.qa_report.read_text(encoding="utf-8"))
    candidate_hash = digest(source)
    if (not qa.get("ok") or qa.get("sha256") != candidate_hash
            or os.path.normcase(qa.get("executable", "")) != os.path.normcase(str(source))
            or not qa.get("cases") or any(case.get("state") != "passed" for case in qa["cases"])):
        raise RuntimeError("QA report does not approve the current build output.")
    resources_path = args.task_dir / (args.label + "-resources.json")
    check_resources(args.repo, source, resources_path)
    expected = args.expected_installed_sha.lower()
    if digest(target) != expected:
        raise RuntimeError("The deployed launcher changed since inspection; preserve it and review the new state.")
    active = running_executable(target)
    if active:
        raise RuntimeError(f"The deployed launcher is open (PIDs {active}); close that launcher before replacement.")
    # Game-root sidecar files disappeared after the first deployment. Preserve
    # rollback copies in the stable repository-local validation directory.
    # Exclusive creation keeps existing backups and makes a separate file.
    stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    backup_folder = args.task_dir / "backups"
    backup_folder.mkdir(parents=True, exist_ok=True)
    backup = backup_folder / ("PlayGTAVI.previous-" + stamp + "-" + uuid.uuid4().hex[:8] + ".exe")
    with target.open("rb") as original, backup.open("xb") as saved:
        shutil.copyfileobj(original, saved)
    shutil.copystat(target, backup)
    if digest(backup) != expected:
        raise RuntimeError("Backup hash does not match the inspected launcher.")
    temporary = target.with_name("PlayGTAVI.next-" + uuid.uuid4().hex + ".exe")
    try:
        shutil.copy2(source, temporary)
        if digest(temporary) != candidate_hash or digest(target) != expected:
            raise RuntimeError("A source/destination changed while staging the launcher.")
        os.replace(temporary, target)
    finally:
        if temporary.exists():
            temporary.unlink()  # Only this invocation's UUID-named temporary copy.
    deployed_hash = digest(target)
    if deployed_hash != candidate_hash:
        raise RuntimeError(f"Post-copy hash mismatch; preserved previous launcher at {backup}.")
    report = {"ok": True, "deployed": str(target), "sha256": deployed_hash,
              "bytes": target.stat().st_size, "backup": str(backup), "backup_sha256": expected,
              "qa_report": str(args.qa_report.resolve()), "resources_report": str(resources_path),
              "runtime_replaced": False, "game_launched": False}
    report_path = args.task_dir / (args.label + ".json")
    write_json(report_path, report)
    emit(report)
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except Exception as exc:
        emit({"ok": False, "error": str(exc)})
        raise SystemExit(1)
