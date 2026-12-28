import { Action, ActionPanel, Detail, Icon, showToast, Toast } from "@raycast/api";
import { execFileSync } from "child_process";
import { useState } from "react";

function findAkkoBin(): string {
  for (const c of [
    "/usr/local/bin/akko-deck",
    "/opt/homebrew/bin/akko-deck",
    `${process.env.HOME}/.cargo/bin/akko-deck`,
    "akko-deck",
  ]) {
    try {
      execFileSync(c, ["--version"], { stdio: "ignore" });
      return c;
    } catch {
      // continue
    }
  }
  return "akko-deck";
}

function readHardwareMarkdown(): string {
  try {
    const bin = findAkkoBin();
    const out = execFileSync(bin, ["hardware", "--raw"], { encoding: "utf-8", timeout: 6000 });
    return "```\n" + out + "\n```";
  } catch (err) {
    return `# Live Hardware Probe Failed\n\n\`\`\`\n${String(err)}\n\`\`\``;
  }
}

export default function LiveHardwareCommand() {
  const [md, setMd] = useState<string>(() => readHardwareMarkdown());

  function refresh() {
    setMd(readHardwareMarkdown());
  }

  function applyLed(mode: number, rgb: string, dazzle: boolean, label: string) {
    try {
      const bin = findAkkoBin();
      const args = ["led-set", "--mode", String(mode), "--brightness", "4", "--speed", "2", "--rgb", rgb];
      if (dazzle) args.push("--dazzle");
      execFileSync(bin, args, { encoding: "utf-8", timeout: 4000 });
      showToast({ style: Toast.Style.Success, title: `Applied LED: ${label}` });
      refresh();
    } catch (err) {
      showToast({ style: Toast.Style.Failure, title: "LED Control Failed", message: String(err) });
    }
  }

  return (
    <Detail
      markdown={md}
      actions={
        <ActionPanel>
          <Action title="Refresh Live HID Telemetry" icon={Icon.ArrowClockwise} onAction={refresh} />
          <Action title="LED: Constant Cyan" icon={Icon.Sun} onAction={() => applyLed(1, "00E5FF", false, "Constant Cyan")} />
          <Action title="LED: Rainbow Wave" icon={Icon.Stars} onAction={() => applyLed(4, "00E5FF", true, "Rainbow Wave")} />
          <Action title="LED: Reactive Ripple" icon={Icon.Bolt} onAction={() => applyLed(5, "FF4081", true, "Ripple")} />
          <Action title="LED: Off (Save Battery)" icon={Icon.Moon} onAction={() => applyLed(0, "000000", false, "Off")} />
        </ActionPanel>
      }
    />
  );
}
