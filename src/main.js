import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import "./style.css";

document.addEventListener("keydown", event => {
  if ((event.ctrlKey || event.metaKey) && ["+", "=", "-", "_", "0"].includes(event.key)) {
    event.preventDefault();
    event.stopPropagation();
  }
}, true);
window.addEventListener("wheel", event => { if (event.ctrlKey) event.preventDefault(); }, { passive: false });
document.addEventListener("contextmenu", event => {
  if (event.target === document.documentElement || event.target === document.body) event.preventDefault();
});

const $ = id => document.getElementById(id);

function activateView(name) {
  document.querySelectorAll("[data-view-button]").forEach(button => {
    const active = button.dataset.viewButton === name;
    button.classList.toggle("active", active);
    button.setAttribute("aria-selected", String(active));
  });
  document.querySelectorAll("[data-view-panel]").forEach(panel => {
    const active = panel.dataset.viewPanel === name;
    panel.classList.toggle("active", active);
    panel.hidden = !active;
  });
  closeInfoPopovers();
}
function activateAdvancedTab(name) {
  document.querySelectorAll("[data-advanced-tab]").forEach(button => {
    const active = button.dataset.advancedTab === name;
    button.classList.toggle("active", active);
    button.setAttribute("aria-selected", String(active));
  });
  document.querySelectorAll("[data-advanced-panel]").forEach(panel => {
    const active = panel.dataset.advancedPanel === name;
    panel.classList.toggle("active", active);
    panel.hidden = !active;
  });
  closeInfoPopovers();
}
function closeInfoPopovers() {
  document.querySelectorAll("[data-info-toggle]").forEach(button => {
    button.setAttribute("aria-expanded", "false");
    const popover = button.parentElement.querySelector(".info-popover");
    if (popover) popover.hidden = true;
  });
}
document.querySelectorAll("[data-view-button]").forEach(button =>
  button.addEventListener("click", () => activateView(button.dataset.viewButton)));
document.querySelectorAll("[data-advanced-tab]").forEach(button =>
  button.addEventListener("click", () => activateAdvancedTab(button.dataset.advancedTab)));
document.addEventListener("click", event => {
  const toggle = event.target.closest("[data-info-toggle]");
  if (toggle) {
    const popover = toggle.parentElement.querySelector(".info-popover");
    const shouldOpen = toggle.getAttribute("aria-expanded") !== "true";
    closeInfoPopovers();
    if (popover && shouldOpen) {
      popover.hidden = false;
      toggle.setAttribute("aria-expanded", "true");
    }
  } else if (!event.target.closest(".info-wrap")) closeInfoPopovers();
});
document.addEventListener("keydown", event => {
  if (event.key === "Escape") closeInfoPopovers();
});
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
  while ($("logs").children.length > 8) $("logs").firstChild.remove();
}
function config() {
  return {
    mode: $("mode").value,
    source: $("source").value.trim(),
    destination: $("destination").value.trim(),
    use_sha256: $("sha256").checked,
    interval_secs: Number($("interval").value || 60),
    profile_name: $("profileName").value.trim() || "Default",
    conflict_policy: $("conflictPolicy").value,
    exclusions: $("exclusions").value.split(/[\n,]/).map(value => value.trim()).filter(Boolean),
    network_retries: Number($("retryAttempts").value || 6),
    retry_delay_secs: Number($("retryDelay").value || 5),
    max_bandwidth_kbps: Number($("bandwidthLimit").value || 0),
    delete_protection: true,
    version_backup: $("versionBackup").checked
  };
}
function applyConfig(value) {
  $("source").value = value.source || "";
  $("destination").value = value.destination || "";
  $("mode").value = value.mode || "one_way";
  $("sha256").checked = value.use_sha256 !== false;
  $("interval").value = value.interval_secs || 60;
  $("profileName").value = value.profile_name || "Default";
  $("conflictPolicy").value = value.conflict_policy || "manual";
  $("exclusions").value = (value.exclusions || []).join(", ");
  $("retryAttempts").value = value.network_retries || 6;
  $("retryDelay").value = value.retry_delay_secs || 5;
  $("bandwidthLimit").value = value.max_bandwidth_kbps || 0;
  $("versionBackup").checked = value.version_backup !== false;
  $("deleteProtection").checked = true;
  updateModeUi();
}
function updateModeUi() {
  const twoWay = $("mode").value === "two_way";
  $("modeTag").textContent = twoWay ? "TWO-WAY UPDATE" : "ONE-WAY UPDATE";
  $("safetyText").innerHTML = twoWay
    ? "<b>Two-way safety:</b> SHA-256 history detects conflicts. Missing files are protected. Conflict policy controls how divergent versions are resolved."
    : "<b>One-way safety:</b> Source updates flow to Destination. Destination-only files are protected and never deleted.";
  $("sha256").disabled = twoWay;
  $("sha256").title = twoWay ? "SHA-256 is required for two-way change and conflict detection." : "";
}
function buttons() {
  const configLocked = autoRunning || syncing;
  $("startAuto").disabled = configLocked;
  $("stopAuto").disabled = !autoRunning;
  $("syncNow").disabled = syncing || autoRunning;
  $("previewPlan").disabled = syncing || autoRunning;
  for (const id of [
    "source", "destination", "browseSource", "browseDestination", "mode",
    "interval", "conflictPolicy", "exclusions", "retryAttempts",
    "retryDelay", "bandwidthLimit", "versionBackup", "deleteProtection",
    "saveConfig", "saveProfile", "loadProfile", "profileName", "profileSelect",
    "deleteProfile", "restoreBackup"
  ]) {
    const element = $(id);
    if (element) element.disabled = configLocked;
  }
  $("sha256").disabled = configLocked || $("mode").value === "two_way";
  $("restoreBackup").title = configLocked
    ? "Stop auto-sync or wait for the current scan before restoring a saved version."
    : "Restore a saved file version. One-way sync may later replace a destination restore with the source copy.";
}
function summary(result, label) {
  $("copied").textContent = result.copied || 0;
  $("skipped").textContent = result.skipped || 0;
  $("errors").textContent = result.errors || 0;
  const extra = (result.planned || result.conflicts || result.protected)
    ? " · " + (result.planned || 0) + " planned · " + (result.conflicts || 0) +
      " conflicts · " + (result.protected || 0) + " protected" : "";
  $("caption").textContent = label + " · " + (result.copied || 0) + " copied · " +
    (result.skipped || 0) + " skipped · " + (result.errors || 0) + " errors" + extra;
  log(result.logs);
  if (result.conflicts) {
    log(["Resolution: open Advanced → Transfer, choose Keep source, Keep destination or Keep both under Conflict policy, then run Two-way sync again. Manual mode deliberately leaves both versions untouched."]);
  }
  if (result.protected) {
    log(["Recovery: a missing-side file was protected rather than recreated or deleted. Restore the missing copy from a saved backup or recover it manually; conflict policy does not override deletion protection."]);
  }
  status((result.errors || 0) ? "Completed with errors" :
    (autoRunning ? "Auto-sync running" : (label === "Sync preview" ? "Preview ready" : "Up to date")),
    (result.errors || 0) ? "warning" : (autoRunning ? "running" : "good"));
}
async function browse(id) {
  try {
    const selected = await open({ directory: true, multiple: false, title: "Select folder" });
    if (typeof selected === "string") $(id).value = selected;
  } catch (error) { status("Folder picker failed", "warning"); log(["ERROR: " + error]); }
}
async function loadProfiles(selected) {
  const names = await invoke("list_profiles");
  const select = $("profileSelect");
  select.replaceChildren(new Option("Select profile", ""));
  for (const name of names) select.add(new Option(name, name));
  if (selected) select.value = selected;
}
async function loadBackups(selected) {
  const entries = await invoke("list_backups");
  const select = $("backupSelect");
  select.replaceChildren(new Option(entries.length ? "Select saved version" : "No saved backups", ""));
  for (const entry of entries) {
    const shortName = String(entry.original_path).split(/[\\/]/).pop();
    const label = entry.created_at + " · " + shortName + " · " + entry.size + " bytes";
    select.add(new Option(label, entry.id));
  }
  if (selected) select.value = selected;
}

$("browseSource").onclick = () => browse("source");
$("browseDestination").onclick = () => browse("destination");
$("mode").onchange = updateModeUi;

$("saveConfig").onclick = async () => {
  try {
    await invoke("save_config", { config: config() });
    log(["Settings saved."]); status("Settings saved", "good");
  } catch (error) { log(["ERROR: " + error]); status("Could not save settings", "warning"); }
};

$("previewPlan").onclick = async () => {
  if (syncing) return;
  try {
    syncing = true; buttons(); status("Creating sync preview...", "running");
    const result = await invoke("preview_sync", { config: config() });
    summary(result, "Sync preview");
    log(["Preview only: no files were copied, replaced or deleted."]);
  } catch (error) { log(["PREVIEW ERROR: " + error]); status("Preview failed", "warning"); }
  finally { syncing = false; buttons(); }
};

$("syncNow").onclick = async () => {
  if (syncing) return;
  syncing = true; buttons(); status("Syncing files...", "transferring");
  try { summary(await invoke("manual_sync", { config: config() }), "Manual sync"); }
  catch (error) { log(["ERROR: " + error]); status("Sync failed", "warning"); }
  finally {
    syncing = false; buttons();
    try { await loadBackups(); } catch (_) {}
  }
};

$("startAuto").onclick = async () => {
  try {
    const current = config();
    await invoke("save_config", { config: current });
    const message = await invoke("start_auto_sync", { config: current });
    autoRunning = true; log([message]); if (!$("statusPill").classList.contains("transferring")) status("Auto-sync running", "running"); buttons();
  } catch (error) { log(["ERROR: " + error]); status("Could not start", "warning"); }
};
$("stopAuto").onclick = async () => {
  try { log([await invoke("stop_auto_sync")]); autoRunning = false; status("Stop requested"); }
  catch (error) { log(["ERROR: " + error]); }
  finally { buttons(); }
};

$("startup").onchange = async event => {
  try {
    await invoke("set_startup_enabled", { enabled: event.target.checked });
    log(["Windows startup " + (event.target.checked ? "enabled" : "disabled")]);
  } catch (error) {
    event.target.checked = !event.target.checked; log(["ERROR: " + error]); status("Startup update failed", "warning");
  }
};


$("saveProfile").onclick = async () => {
  const name = $("profileName").value.trim();
  try {
    await invoke("save_profile", { name, config: config() });
    await loadProfiles(name); log(["Profile " + name + " saved."]); status("Profile saved", "good");
  } catch (error) { log(["PROFILE ERROR: " + error]); status("Could not save profile", "warning"); }
};
$("loadProfile").onclick = async () => {
  const name = $("profileSelect").value;
  if (!name) return;
  try {
    const saved = await invoke("load_profile", { name });
    applyConfig(saved); log(["Profile " + name + " loaded."]);
  } catch (error) { log(["PROFILE ERROR: " + error]); status("Could not load profile", "warning"); }
};
$("deleteProfile").onclick = async () => {
  const name = $("profileSelect").value;
  if (!name) return;
  if (!confirm("Delete profile " + name + "? This does not delete synced files.")) return;
  try { await invoke("delete_profile", { name }); await loadProfiles(""); log(["Profile " + name + " deleted."]); }
  catch (error) { log(["PROFILE ERROR: " + error]); }
};
$("refreshBackups").onclick = async () => {
  try { await loadBackups(""); log(["Backup list refreshed."]); }
  catch (error) { log(["BACKUP ERROR: " + error]); }
};
$("restoreBackup").onclick = async () => {
  const id = $("backupSelect").value;
  if (!id) return;
  const oneWayWarning = $("mode").value === "one_way"
    ? "\n\nOne-way mode treats Source as authoritative. If this backup belongs to a Destination file, the next sync may replace the restored content with the current Source copy."
    : "";
  if (!confirm("Restore this saved version over the current file? The current file will first be backed up." + oneWayWarning)) return;
  if (syncing || autoRunning) {
    status("Stop auto-sync and wait for the active operation before restoring.", "warning");
    return;
  }
  syncing = true;
  buttons();
  status("Restoring saved version...", "transferring");
  try {
    log([await invoke("restore_backup", { id })]);
    await loadBackups("");
    status("Backup restored", "good");
  } catch (error) {
    log(["RESTORE ERROR: " + error]);
    status("Restore failed", "warning");
  } finally {
    syncing = false;
    buttons();
  }
};
$("exportReport").onclick = async () => {
  try {
    const path = await invoke("export_sync_history");
    log(["CSV report saved: " + path]); status("Report exported", "good");
  } catch (error) { log(["REPORT ERROR: " + error]); status("Report export failed", "warning"); }
};
$("clearLogs").onclick = () => {
  $("logs").replaceChildren();
  const paragraph = document.createElement("p");
  paragraph.className = "empty";
  paragraph.textContent = "View cleared. Persistent history and log files on disk are unchanged.";
  $("logs").append(paragraph);
};


function applyBackgroundImage(path) {
  const assetUrl = convertFileSrc(path);
  document.documentElement.style.setProperty("--user-background-image", "url(" + JSON.stringify(assetUrl) + ")");
  document.documentElement.classList.add("photo-theme");
  document.body.classList.add("photo-theme");
  $("backgroundStatus").textContent = "Custom picture applied";
}
async function loadBackgroundImage() {
  const path = await invoke("get_background_image");
  if (path) applyBackgroundImage(path);
  else {
    document.documentElement.style.removeProperty("--user-background-image");
    document.documentElement.classList.remove("photo-theme");
    document.body.classList.remove("photo-theme");
    $("backgroundStatus").textContent = "Using the default theme";
  }
}
$("uploadBackground").onclick = async () => {
  try {
    const selected = await open({
      title: "Choose a background picture",
      multiple: false,
      directory: false,
      filters: [{ name: "Pictures", extensions: ["png", "jpg", "jpeg", "webp"] }]
    });
    if (typeof selected !== "string") return;
    $("backgroundStatus").textContent = "Importing picture...";
    const savedPath = await invoke("set_background_image", { path: selected });
    applyBackgroundImage(savedPath);
    log(["Custom picture theme applied and saved on this PC."]);
  } catch (error) {
    $("backgroundStatus").textContent = "Could not apply picture";
    log(["THEME ERROR: " + error]);
  }
};
$("clearBackground").onclick = async () => {
  try {
    await invoke("clear_background_image");
    document.documentElement.style.removeProperty("--user-background-image");
    document.documentElement.classList.remove("photo-theme");
    document.body.classList.remove("photo-theme");
    $("backgroundStatus").textContent = "Using the default theme";
    log(["Custom picture theme removed."]);
  } catch (error) {
    log(["THEME ERROR: " + error]);
  }
};
let uninstallMode = "";
function clearUninstallPasswordForm() {
  for (const id of ["currentUninstallPassword", "newUninstallPassword", "confirmUninstallPassword"]) $(id).value = "";
  document.querySelectorAll("[data-password-toggle]").forEach(button => {
    const input = $(button.dataset.passwordToggle);
    if (input) input.type = "password";
    button.textContent = "Show";
    button.setAttribute("aria-pressed", "false");
  });
}
function uninstallMessage(message, kind = "") {
  const output = $("uninstallMessage");
  output.textContent = message;
  output.dataset.kind = kind;
}
async function refreshUninstallPasswordStatus() {
  const enabled = await invoke("uninstall_password_enabled");
  $("uninstallActionsHome").hidden = false;
  $("uninstallEditor").hidden = true;
  $("enableUninstallPassword").hidden = enabled;
  $("changeUninstallPassword").hidden = !enabled;
  $("removeUninstallPassword").hidden = !enabled;
  $("uninstallStatus").textContent = enabled ? "Password protection is active" : "Password protection is off";
  $("uninstallDescription").textContent = enabled
    ? "A password is required before a normal Windows uninstall."
    : "Protect the normal Windows uninstall action with a password.";
  $("uninstallState").textContent = enabled ? "PROTECTED" : "NOT PROTECTED";
  $("uninstallState").dataset.state = enabled ? "enabled" : "disabled";
  $("uninstallShield").textContent = enabled ? "✓" : "!";
  uninstallMode = "";
}
function openUninstallEditor(mode) {
  uninstallMode = mode;
  clearUninstallPasswordForm();
  $("uninstallActionsHome").hidden = true;
  $("uninstallEditor").hidden = false;
  $("currentPasswordWrap").hidden = mode === "enable";
  $("newPasswordWrap").hidden = mode === "remove";
  $("confirmPasswordWrap").hidden = mode === "remove";
  $("uninstallPolicy").textContent = mode === "remove"
    ? "Enter the current password to confirm removal of uninstall protection."
    : "Use 8–128 printable ASCII characters. Changing an existing password requires the current password.";
  $("saveUninstallPassword").textContent = mode === "enable"
    ? "Enable protection" : (mode === "change" ? "Save new password" : "Confirm removal");
  $("saveUninstallPassword").className = mode === "remove" ? "danger" : "primary";
  uninstallMessage(mode === "remove"
    ? "Protection remains active until the current password is verified."
    : "Your password is stored as a salted hash on this PC.");
  const first = mode === "enable" ? "newUninstallPassword" : "currentUninstallPassword";
  $(first).focus();
}
$("enableUninstallPassword").onclick = () => openUninstallEditor("enable");
$("changeUninstallPassword").onclick = () => openUninstallEditor("change");
$("removeUninstallPassword").onclick = () => openUninstallEditor("remove");
$("cancelUninstallEdit").onclick = async () => {
  clearUninstallPasswordForm();
  try { await refreshUninstallPasswordStatus(); }
  catch (error) { uninstallMessage("Could not refresh protection status: " + error, "warning"); }
};
document.querySelectorAll("[data-password-toggle]").forEach(button => {
  button.addEventListener("click", () => {
    const input = $(button.dataset.passwordToggle);
    if (!input) return;
    const visible = input.type === "password";
    input.type = visible ? "text" : "password";
    button.textContent = visible ? "Hide" : "Show";
    button.setAttribute("aria-pressed", String(visible));
  });
});
$("saveUninstallPassword").onclick = async () => {
  const currentPassword = $("currentUninstallPassword").value;
  const newPassword = $("newUninstallPassword").value;
  const confirmation = $("confirmUninstallPassword").value;
  const mode = uninstallMode;
  if (!mode) return;
  if ((mode === "change" || mode === "remove") && !currentPassword) {
    uninstallMessage("Enter the current password to continue.", "warning");
    $("currentUninstallPassword").focus();
    return;
  }
  if (mode !== "remove") {
    if (newPassword.length < 8 || newPassword.length > 128 || !/^[\x20-\x7e]+$/.test(newPassword)) {
      uninstallMessage("Use 8–128 printable ASCII characters for the new password.", "warning");
      $("newUninstallPassword").focus();
      return;
    }
    if (newPassword !== confirmation) {
      uninstallMessage("The new password and confirmation do not match.", "warning");
      $("confirmUninstallPassword").focus();
      return;
    }
  } else if (!confirm("Remove uninstall password protection? Windows will no longer ask for a password before uninstalling Folder Sync.")) {
    return;
  }
  const button = $("saveUninstallPassword");
  button.disabled = true;
  try {
    if (mode === "remove") {
      await invoke("remove_uninstall_password", { currentPassword });
    } else {
      await invoke("set_uninstall_password", {
        currentPassword: mode === "change" ? currentPassword : null,
        newPassword,
        confirmation
      });
    }
    clearUninstallPasswordForm();
    await refreshUninstallPasswordStatus();
    uninstallMessage(mode === "remove"
      ? "Uninstall password protection has been removed."
      : (mode === "change" ? "Your uninstall password has been changed." : "Uninstall password protection is now enabled."),
      "success");
    log([mode === "remove" ? "Windows uninstall password protection removed."
      : (mode === "change" ? "Windows uninstall password changed." : "Windows uninstall password enabled.")]);
  } catch (error) {
    uninstallMessage(String(error), "warning");
    log(["UNINSTALL PASSWORD ERROR: " + error]);
  } finally {
    button.disabled = false;
  }
};

async function init() {
  try {
    const saved = await invoke("load_config");
    if (saved) applyConfig(saved);
    else applyConfig({ source: "", destination: "", mode: "one_way" });
    $("startup").checked = await invoke("get_startup_enabled");
    if ($("startup").checked) await invoke("set_startup_enabled", { enabled: true });
    await loadProfiles($("profileName").value);
    await loadBackups("");
    updateModeUi(); log(["Application ready. Settings loaded."]);
  } catch (error) {
    updateModeUi(); log(["WARN: Settings could not be loaded: " + error]);
  }
  try { await loadBackgroundImage(); }
  catch (error) { $("backgroundStatus").textContent = "Saved picture unavailable"; log(["THEME WARN: " + error]); }
  try { await refreshUninstallPasswordStatus(); }
  catch (error) { $("uninstallStatus").textContent = "Password status unavailable"; log(["UNINSTALL PASSWORD WARN: " + error]); }
  await listen("sync-start", () => {
    syncing = true;
    buttons();
    status("Syncing files...", "transferring");
  });
  await listen("sync-update", async event => {
    summary(event.payload, "Background sync");
    syncing = false;
    buttons();
    try { await loadBackups(""); } catch (_) {}
  });
  await listen("sync-log", event => log([event.payload]));
  if (await invoke("is_startup_launch")) {
    await invoke("hide_startup_window");
    try {
      const saved = await invoke("load_config");
      if (saved) {
        const message = await invoke("start_auto_sync", { config: saved });
        autoRunning = true; log([message]); if (!$("statusPill").classList.contains("transferring")) status("Auto-sync running", "running"); buttons();
      } else log(["No saved settings; configure folders first."]);
    } catch (error) { log(["Startup sync failed: " + error]); status("Startup sync failed", "warning"); }
  }
}
init();
