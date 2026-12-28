import { Action, ActionPanel, Color, Icon, List } from "@raycast/api";
import { execFileSync } from "child_process";
import { useMemo, useState } from "react";

interface AkkoItem {
  id: string;
  kind: string;
  title: string;
  subtitle: string;
  category: string;
  alt_keys: string[];
  hold_duration: string | null;
  os_scope: string;
  led_feedback: string;
  details: string;
  models: string[];
  hid_opcode: string | null;
  tags: string[];
}

function findAkkoBin(): string {
  const candidates = [
    "/usr/local/bin/akko-deck",
    "/opt/homebrew/bin/akko-deck",
    `${process.env.HOME}/.cargo/bin/akko-deck`,
    `${process.env.HOME}/.local/bin/akko-deck`,
    "akko-deck",
  ];
  for (const c of candidates) {
    try {
      execFileSync(c, ["--version"], { stdio: "ignore" });
      return c;
    } catch {
      // try next
    }
  }
  return "akko-deck";
}

function loadItems(query: string, category: string): { items: AkkoItem[]; error?: string } {
  try {
    const bin = findAkkoBin();
    const args = ["query", "--all", "--format", "raycast"];
    if (category !== "all") {
      args.push("--category", category);
    }
    if (query.trim().length > 0) {
      args.push(...query.trim().split(/\s+/));
    }
    const raw = execFileSync(bin, args, { encoding: "utf-8", timeout: 4000 });
    return { items: JSON.parse(raw) as AkkoItem[] };
  } catch (err) {
    return { items: [], error: String(err) };
  }
}

export default function SearchShortcutsCommand() {
  const [searchText, setSearchText] = useState("");
  const [category, setCategory] = useState("all");

  const { items, error } = useMemo(() => loadItems(searchText, category), [searchText, category]);

  return (
    <List
      isShowingDetail
      searchText={searchText}
      onSearchTextChange={setSearchText}
      searchBarPlaceholder="Search Akko keys, LEDs, indicators, battery, mac, 0x87..."
      searchBarAccessory={
        <List.Dropdown tooltip="Filter Category" value={category} onChange={setCategory}>
          <List.Dropdown.Item title="ALL Categories (No Hiding)" value="all" />
          <List.Dropdown.Item title="Connectivity & Wireless" value="connectivity" />
          <List.Dropdown.Item title="Main Backlight & RGB" value="main-led" />
          <List.Dropdown.Item title="Side / Underglow LEDs" value="side-led" />
          <List.Dropdown.Item title="Indicators & Status LEDs" value="indicators" />
          <List.Dropdown.Item title="OS Modes (Win/Mac/Linux)" value="os-layers" />
          <List.Dropdown.Item title="Media, Volume & Apps" value="media-apps" />
          <List.Dropdown.Item title="Hardware Locks & Resets" value="hardware-toggles" />
          <List.Dropdown.Item title="Knob & LCD Screen" value="knob-screen" />
          <List.Dropdown.Item title="Magnetic / Hall-Effect / Gaming" value="hall-effect" />
          <List.Dropdown.Item title="Profiles, Custom RGB & Macros" value="profiles-macros" />
          <List.Dropdown.Item title="Power, Battery & Sleep" value="power-battery" />
          <List.Dropdown.Item title="HID Protocol & Internals" value="vendor-protocol" />
        </List.Dropdown>
      }
    >
      {error ? (
        <List.EmptyView
          icon={Icon.ExclamationMark}
          title="akko-deck binary not found"
          description={`Install via plugins/macos/install-macos.sh. Error: ${error}`}
        />
      ) : (
        items.map((item) => {
          const md = [
            `# \`${item.subtitle}\``,
            `## ${item.title}`,
            "",
            `**Category:** ${item.category} (${item.os_scope})`,
            item.hold_duration ? `**Hold / Trigger:** ${item.hold_duration}` : null,
            item.alt_keys.length ? `**Alt Keys:** ${item.alt_keys.join(" | ")}` : null,
            `**LED Feedback:** ${item.led_feedback}`,
            item.hid_opcode ? `**HID Opcode:** \`${item.hid_opcode}\`` : null,
            `**Models:** ${item.models.join(", ")}`,
            "",
            `### Full Details (No Hiding)`,
            item.details,
          ]
            .filter(Boolean)
            .join("\n\n");

          return (
            <List.Item
              key={item.id}
              title={item.title}
              subtitle={item.subtitle}
              icon={{
                source: item.kind === "led-effect" ? Icon.Sun : item.kind === "indicator" ? Icon.LightBulb : Icon.Keyboard,
                tintColor: item.kind === "led-effect" ? Color.Magenta : item.kind === "indicator" ? Color.Yellow : Color.Blue,
              }}
              detail={<List.Item.Detail markdown={md} />}
              actions={
                <ActionPanel>
                  <Action.CopyToClipboard title="Copy Shortcut" content={`${item.subtitle} — ${item.title}`} />
                  <Action.CopyToClipboard title="Copy Full Details" content={md} />
                </ActionPanel>
              }
            />
          );
        })
      )}
    </List>
  );
}
