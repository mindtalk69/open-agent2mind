"use strict";

// No framework, no CDN, no @tauri-apps/api package: the IPC bridge is
// injected by Tauri itself, and `connect-src ipc:` in tauri.conf.json allows it.
function invoke(cmd, args) {
  return window.__TAURI_INTERNALS__.invoke(cmd, args);
}

var form = document.getElementById("connect-form");
var serverInput = document.getElementById("server");
var tokenInput = document.getElementById("token");
var rememberInput = document.getElementById("remember");
var button = document.getElementById("connect-button");
var errorLine = document.getElementById("error");
var userInteracted = false;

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
      server: serverInput.value,
      token: tokenInput.value,
      remember: rememberInput.checked,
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
  if (typeof saved === "string" && saved !== "") {
    serverInput.value = saved;
  }
  var params = new URLSearchParams(window.location.search);
  // Auto-connect only when launched without ?manual=1. The token stays in
  // the OS keychain: an empty token tells the Rust command to use the saved one.
  if (typeof saved === "string" && saved !== "" && !params.getAll("manual").includes("1")) {
    await doConnect();
  }
});
