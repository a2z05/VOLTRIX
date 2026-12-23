import { exec } from "kernelsu";
window.VoltrixKsuExec = async (args) => {
  const allowed = new Set(["status","set-profile","set-slow-duration","set-charge-limit","set-night","set-night-target","set-night-finish","set-popup","diagnose","reconcile"]);
  if (!Array.isArray(args) || args.length < 1 || args.length > 2 || !allowed.has(args[0]) || args.some(x => !/^[a-zA-Z0-9:_-]+$/.test(String(x)))) throw new Error("Invalid command");
  const quote = x => "'" + String(x).replace(/'/g, "'\\''") + "'";
  const command = ["/data/adb/modules/voltrix/bin/voltrixctl", ...args].map(quote).join(" ");
  const r = await exec(command);
  return { exit_code: r.errno, stdout: r.stdout || "", stderr: r.stderr || "" };
};
