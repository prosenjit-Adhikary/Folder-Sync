import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import "./style.css";
const $=id=>document.getElementById(id);
let autoRunning=false,syncing=false;
function status(message,kind=""){ $("statusText").textContent=message; $("statusPill").className="pill "+kind; }
function log(lines){if(!Array.isArray(lines)||!lines.length)return;const empty=$("logs").querySelector(".empty");if(empty)empty.remove();for(const line of lines){const e=document.createElement("div");e.className="log-line";e.textContent=String(line);$("logs").append(e);}while($("logs").children.length>1200)$("logs").firstChild.remove();$("logs").scrollTop=$("logs").scrollHeight;}
function config(){return {source:$("source").value.trim(),destination:$("destination").value.trim(),use_sha256:$("sha256").checked,interval_secs:Number($("interval").value||60)};}
function buttons(){$("startAuto").disabled=autoRunning;$("stopAuto").disabled=!autoRunning;$("syncNow").disabled=syncing;for(const id of ["source","destination","browseSource","browseDestination"])$(id).disabled=autoRunning;}
function summary(r,label){$("copied").textContent=r.copied??0;$("skipped").textContent=r.skipped??0;$("errors").textContent=r.errors??0;$("caption").textContent=label+" · "+(r.copied??0)+" copied · "+(r.skipped??0)+" skipped · "+(r.errors??0)+" errors";log(r.logs);status((r.errors??0)?"Completed with errors":(autoRunning?"Auto-sync running":"Up to date"),(r.errors??0)?"warning":(autoRunning?"running":"good"));}
async function browse(id){try{const p=await open({directory:true,multiple:false,title:"Select folder"});if(typeof p==="string")$(id).value=p;}catch(e){status("Folder picker failed","warning");log(["ERROR: "+e]);}}
$("browseSource").onclick=()=>browse("source");$("browseDestination").onclick=()=>browse("destination");
$("saveConfig").onclick=async()=>{try{await invoke("save_config",{config:config()});log(["Settings saved."]);status("Settings saved","good");}catch(e){log(["ERROR: "+e]);status("Could not save settings","warning");}};
$("syncNow").onclick=async()=>{if(syncing)return;syncing=true;buttons();status("Syncing now...","running");try{summary(await invoke("manual_sync",{config:config()}),"Manual sync");}catch(e){log(["ERROR: "+e]);status("Sync failed","warning");}finally{syncing=false;buttons();}};
$("startAuto").onclick=async()=>{try{const c=config();await invoke("save_config",{config:c});const msg=await invoke("start_auto_sync",{config:c});autoRunning=true;log([msg]);status("Auto-sync running","running");buttons();}catch(e){log(["ERROR: "+e]);status("Could not start","warning");}};
$("stopAuto").onclick=async()=>{try{log([await invoke("stop_auto_sync")]);autoRunning=false;status("Stop requested");}catch(e){log(["ERROR: "+e]);}finally{buttons();}};
$("startup").onchange=async e=>{try{await invoke("set_startup_enabled",{enabled:e.target.checked});log(["Windows startup "+(e.target.checked?"enabled":"disabled")]);}catch(err){e.target.checked=!e.target.checked;log(["ERROR: "+err]);status("Startup update failed","warning");}};
$("clearLogs").onclick=()=>{$("logs").replaceChildren();const p=document.createElement("p");p.className="empty";p.textContent="View cleared. The log file on disk is unchanged.";$("logs").append(p);};
async function init(){try{const s=await invoke("load_config");if(s){$("source").value=s.source??"";$("destination").value=s.destination??"";$("sha256").checked=s.use_sha256??true;$("interval").value=s.interval_secs??60;}$("startup").checked=await invoke("get_startup_enabled");log(["Application ready. Settings loaded."]);}catch(e){log(["WARN: Settings could not be loaded: "+e]);}await listen("sync-update",e=>summary(e.payload,"Automatic sync"));await listen("sync-log",e=>log([e.payload]));}
init();
