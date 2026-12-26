import { strict as assert } from "node:assert";
import { spawnSync } from "node:child_process";
import * as fs from "node:fs";
import { tmpdir } from "node:os";
import { isAbsolute, join, resolve } from "node:path";

function executable(name: string): string {
  const value = process.env[name];
  assert(value && isAbsolute(value), name + " must be an absolute executable");
  fs.accessSync(value, fs.constants.X_OK);
  return fs.realpathSync(value);
}

const code = executable("VSCODE_EXECUTABLE_PATH");
const server = executable("RATTLE_TEST_SERVER");
const proxy = executable("RATTLE_TEST_PROXY");
const extension = resolve(__dirname, "../..");
const fixture = resolve(extension, "../../fixtures/m1/a");

for (const order of ["caller", "provider", "restricted"]) {
  const home = fs.realpathSync(fs.mkdtempSync(join(tmpdir(), "rattle-vscode-")));
  const folder = join(home, "project copy");
  const user = join(home, "profile", "User");
  const tools = join(home, "trusted tools");
  const relay = join(tools, "delay_proxy");
  const command = join(tools, "trace launch");
  try {
    fs.cpSync(fixture, folder, { recursive: true });
    fs.mkdirSync(user, { recursive: true });
    fs.mkdirSync(tools, { mode: 0o700 });
    fs.copyFileSync(proxy, relay);
    fs.chmodSync(relay, 0o700);
    fs.writeFileSync(command, `#!/bin/sh
set -eu
printf '%s\\n' "$0" "$PWD" "$#" "$@" >> "$RATTLE_TEST_TOOLS/launch"
exec "$RATTLE_TEST_TOOLS/delay_proxy" "$@"
`);
    fs.chmodSync(command, 0o700);
    fs.writeFileSync(join(tools, "delay_proxy.json"), JSON.stringify({
      server, workspace: folder, mode: "--pass", fixture: "m1/a", timeoutMs: 30000,
    }), { mode: 0o600 });

    fs.writeFileSync(join(user, "settings.json"), JSON.stringify({
      "rattleTools.serverPath": command, "files.autoSave": "off",
      "editor.wordBasedSuggestions": "off", "editor.quickSuggestions": false,
      "editor.suggestOnTriggerCharacters": false, "workbench.editor.enablePreview": false,
      "security.workspace.trust.startupPrompt": "never", "workbench.startupEditor": "none",
    }));
    fs.mkdirSync(join(folder, ".vscode"));
    fs.writeFileSync(join(folder, ".vscode/settings.json"), JSON.stringify({
      "rattleTools.serverPath": join(folder, "absent"),
    }));
    for (const name of ["lib.rs", "Other.core.antt", "Other.CORE.ANTT", "Other.antt"]) {
      fs.writeFileSync(join(folder, name), "test\n");
    }

    // Only the fresh, inert copy runs with the trust prompt disabled.
    const host = spawnSync(code, [
      "--disable-extensions", "--disable-updates", "--disable-telemetry", "--disable-gpu",
      "--disable-dev-shm-usage", "--skip-welcome", "--skip-release-notes",
      ...(order === "restricted" ? [] : ["--disable-workspace-trust"]),
      "--user-data-dir=" + join(home, "profile"), "--extensions-dir=" + join(home, "extensions"),
      "--extensionDevelopmentPath=" + extension,
      "--extensionTestsPath=" + join(__dirname, "index.js"), folder,
    ], {
      stdio: "inherit", timeout: 90000,
      env: { ...process.env, RATTLE_TEST_ORDER: order, RATTLE_TEST_TOOLS: tools },
    });
    if (host.error) throw host.error;
    assert.equal(host.status, 0, order + " host failed");
    assert.equal(fs.readFileSync(join(tools, "passed"), "utf8"), order);
    for (const path of ["src/lib.rt", "specs/Lib.antt"]) {
      assert.deepEqual(fs.readFileSync(join(folder, path)), fs.readFileSync(join(fixture, path)));
    }
    console.log("Passed " + order + " in a fresh Extension Development Host");
  } finally {
    fs.rmSync(home, { recursive: true, force: true, maxRetries: 3 });
  }
}
