import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import "./style.css";

// A desktop window must not behave like a browser page: block WebView zoom gestures/shortcuts.
document.addEventListener("keydown", event => {
  if ((event.ctrlKey || event.metaKey) && ["+", "=", "-", "_", "0"].includes(event.key)) {
    event.preventDefault();
    event.stopPropagation();
  }
}, true);
window.addEventListener("wheel", event => {
  if (event.ctrlKey) event.preventDefault();
}, { passive: false });
document.addEventListener("contextmenu", event => {
  if (event.target === document.documentElement || event.target === document.body) event.preventDefault();
});

const $ = id => document.getElementById(id);
let autoRunning = false;
let syncing = false;

function status(message, kind = "") {
  $("statusText").textContent = message;
  $("statusPill").className = "pill " + kind;
}
function log(lines) {
  if (!Array.isArray(lines) || !lines.length) return;
  const empty = $("logs").querySelector(".empty");
  if (empty) empty.remove();
  for (const line of lines) {
    const element = document.createElement("div");
    element.className = "log-line";
    element.textContent = String(line);
    $("logs").append(element);
  }
  while ($("logs").children.length > 1200) $("logs").firstChild.remove();
  $("logs").scrollTop = $("logs").scrollHeight;
}
function config() {
  return {
    mode: $("mode").value,
    source: $("source").value.trim(),
    destination: $("destination").value.trim(),
    use_sha256: $("sha256").checked,
    interval_secs: Number($("interval").value || 60)
  };
}
function updateModeUi() {
  const twoWay = $("mode").value === "two_way";
  $("modeTag").textContent = twoWay ? "TWO-WAY UPDATE" : "ONE-WAY UPDATE";
  $("safetyText").innerHTML = twoWay
    ? "<b>Two-way safety:</b> New and changed files sync in both directions. SHA-256 history detects conflicts. Deletions are not propagated; conflicts require manual review."
    : "<b>One-way safety:</b> New and changed files are copied from Source to Destination. Destination-only files are never deleted.";
  $("sha256").disabled = twoWay;
  $("sha256").title = twoWay ? "SHA-256 is required for two-way change and conflict detection." : "";
}
function buttons() {
  $("startAuto").disabled = autoRunning;
  $("stopAuto").disabled = !autoRunning;
  $("syncNow").disabled = syncing;
  for (const id of ["source", "destination", "browseSource", "browseDestination", "mode"]) {
    $(id).disabled = autoRunning;
  }
  $("interval").disabled = autoRunning;
}
function summary(result, label) {
  $("copied").textContent = result.copied ?? 0;
  $("skipped").textContent = result.skipped ?? 0;
  $("errors").textContent = result.errors ?? 0;
  $("caption").textContent = label + " · " + (result.copied ?? 0) + " copied · " +
    (result.skipped ?? 0) + " skipped · " + (result.errors ?? 0) + " errors";
  log(result.logs);
  status((result.errors ?? 0) ? "Completed with errors" :
    (autoRunning ? "Auto-sync running" : "Up to date"),
    (result.errors ?? 0) ? "warning" : (autoRunning ? "running" : "good"));
}
async function browse(id) {
  try {
    const selected = await open({ directory: true, multiple: false, title: "Select folder" });
    if (typeof selected === "string") $(id).value = selected;
  } catch (error) {
    status("Folder picker failed", "warning");
    log(["ERROR: " + error]);
  }
}

$("browseSource").onclick = () => browse("source");
$("browseDestination").onclick = () => browse("destination");
$("mode").onchange = updateModeUi;
$("saveConfig").onclick = async () => {
  try {
    await invoke("save_config", { config: config() });
    log(["Settings saved."]);
    status("Settings saved", "good");
  } catch (error) {
    log(["ERROR: " + error]);
    status("Could not save settings", "warning");
  }
};
$("syncNow").onclick = async () => {
  if (syncing) return;
  syncing = true;
  buttons();
  status("Syncing now...", "running");
  try {
    summary(await invoke("manual_sync", { config: config() }), "Manual sync");
  } catch (error) {
    log(["ERROR: " + error]);
    status("Sync failed", "warning");
  } finally {
    syncing = false;
    buttons();
  }
};
$("startAuto").onclick = async () => {
  try {
    const current = config();
    await invoke("save_config", { config: current });
    const message = await invoke("start_auto_sync", { config: current });
    autoRunning = true;
    log([message]);
    status("Auto-sync running", "running");
    buttons();
  } catch (error) {
    log(["ERROR: " + error]);
    status("Could not start", "warning");
  }
};
$("stopAuto").onclick = async () => {
  try {
    log([await invoke("stop_auto_sync")]);
    autoRunning = false;
    status("Stop requested");
  } catch (error) {
    log(["ERROR: " + error]);
  } finally {
    buttons();
  }
};
$("startup").onchange = async event => {
  try {
    await invoke("set_startup_enabled", { enabled: event.target.checked });
    log(["Windows startup " + (event.target.checked ? "enabled" : "disabled")]);
  } catch (error) {
    event.target.checked = !event.target.checked;
    log(["ERROR: " + error]);
    status("Startup update failed", "warning");
  }
};
$("toggleActivity").onclick = async () => {
  const content = $("activityContent");
  const expanded = content.hidden;
  content.hidden = !expanded;
  $("toggleActivity").textContent = expanded ? "Hide Activity" : "Show Activity";
  $("toggleActivity").setAttribute("aria-expanded", String(expanded));
  try {
    await invoke("set_activity_expanded", { expanded });
  } catch (error) {
    content.hidden = expanded;
    $("toggleActivity").textContent = expanded ? "Show Activity" : "Hide Activity";
    $("toggleActivity").setAttribute("aria-expanded", String(!expanded));
    log(["Could not resize window: " + error]);
  }
};

$("clearLogs").onclick = () => {
  $("logs").replaceChildren();
  const paragraph = document.createElement("p");
  paragraph.className = "empty";
  paragraph.textContent = "View cleared. The log file on disk is unchanged.";
  $("logs").append(paragraph);
};

async function init() {
  try {
    await invoke("set_activity_expanded", { expanded: false });
    const saved = await invoke("load_config");
    if (saved) {
      $("source").value = saved.source ?? "";
      $("destination").value = saved.destination ?? "";
      $("mode").value = saved.mode ?? "one_way";
      $("sha256").checked = saved.use_sha256 ?? true;
      $("interval").value = saved.interval_secs ?? 60;
    }
    $("startup").checked = await invoke("get_startup_enabled");
    if ($("startup").checked) await invoke("set_startup_enabled", { enabled: true });
    updateModeUi();
    log(["Application ready. Settings loaded."]);
  } catch (error) {
    updateModeUi();
    log(["WARN: Settings could not be loaded: " + error]);
  }
  await listen("sync-update", event => summary(event.payload, "Automatic sync"));
  await listen("sync-log", event => log([event.payload]));
  if (await invoke("is_startup_launch")) {
    await invoke("hide_startup_window");
    try {
      const saved = await invoke("load_config");
      if (saved) {
        const message = await invoke("start_auto_sync", { config: saved });
        autoRunning = true;
        log([message]);
        status("Auto-sync running", "running");
        buttons();
      } else { log(["No saved settings; configure folders first."]); }
    } catch (error) { log(["Startup sync failed: " + error]); status("Startup sync failed", "warning"); }
  }
}
init();
