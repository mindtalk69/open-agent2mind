"use strict";

// No framework, no CDN, no @tauri-apps/api package: the IPC bridge is
// injected by Tauri itself, and `connect-src ipc:` in tauri.conf.json allows it.
function invoke(cmd, args) {
  return window.__TAURI_INTERNALS__.invoke(cmd, args);
}

var form = document.getElementById("connect-form");
var serverInput = document.getElementById("server");
var serverFields = document.getElementById("server-fields");
var sshInput = document.getElementById("use-ssh");
var sshFields = document.getElementById("ssh-fields");
var hostInput = document.getElementById("ssh-host");
var userInput = document.getElementById("ssh-user");
var keyPathInput = document.getElementById("ssh-key-path");
var remotePortInput = document.getElementById("remote-port");
var sshPortInput = document.getElementById("ssh-port");
var tokenInput = document.getElementById("token");
var rememberInput = document.getElementById("remember");
var button = document.getElementById("connect-button");
var errorLine = document.getElementById("error");
var userInteracted = false;

function updateSshFields() {
  serverFields.hidden = sshInput.checked;
  serverInput.disabled = sshInput.checked;
  sshFields.hidden = !sshInput.checked;
  sshFields.disabled = !sshInput.checked;
  sshInput.setAttribute("aria-expanded", String(sshInput.checked));
}

sshInput.addEventListener("change", updateSshFields);

function showError(message) {
  errorLine.textContent = message || "";
}

function setBusy(busy) {
  button.disabled = busy;
  button.textContent = busy ? "Connecting…" : "Connect";
}

async function doConnect() {
  if (button.disabled) return;
  setBusy(true);
  showError("");
  try {
    await invoke("connect", {
      server: sshInput.checked ? "" : serverInput.value,
      token: tokenInput.value,
      remember: rememberInput.checked,
      tunnel: sshInput.checked ? {
        host: hostInput.value,
        user: userInput.value,
        key_path: keyPathInput.value || null,
        remote_port: Number(remotePortInput.value),
        ssh_port: Number(sshPortInput.value),
      } : null,
    });
    // On success the window navigates to the dashboard and this page unloads,
    // so the button stays in its "Connecting…" state.
  } catch (error) {
    showError(typeof error === "string" ? error : String(error));
    setBusy(false);
    tokenInput.focus();
    tokenInput.select();
  }
}

form.addEventListener("submit", function (event) {
  event.preventDefault();
  userInteracted = true;
  doConnect();
});

form.addEventListener("input", function () {
  userInteracted = true;
});

window.addEventListener("DOMContentLoaded", async function () {
  var saved = null;
  try {
    saved = await invoke("saved_server");
  } catch (error) {
    if (!userInteracted) {
      showError(typeof error === "string" ? error : String(error));
    }
  }
  // A slow keychain lookup must not replace edits or start a second connection.
  if (userInteracted) return;
  if (saved && (saved.tunnel || saved.server)) {
    serverInput.value = saved.tunnel ? "" : saved.server;
    if (saved.tunnel) {
      sshInput.checked = true;
      hostInput.value = saved.tunnel.host;
      userInput.value = saved.tunnel.user;
      keyPathInput.value = saved.tunnel.key_path || "";
      remotePortInput.value = saved.tunnel.remote_port;
      sshPortInput.value = saved.tunnel.ssh_port;
      updateSshFields();
    }
  }
  var params = new URLSearchParams(window.location.search);
  // Auto-connect only when launched without ?manual=1. The token stays in
  // the OS keychain: an empty token tells the Rust command to use the saved one.
  if (saved && (saved.tunnel || saved.server) && !params.getAll("manual").includes("1")) {
    await doConnect();
  }
});
