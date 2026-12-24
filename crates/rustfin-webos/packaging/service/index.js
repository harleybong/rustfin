/* Servico JS minimo do RustFin no webOS, padrao webosbrew.
   Unico trabalho: lancar e vigiar o binario Rust que mora ao lado
   deste arquivo no pacote. A logica toda fica no Rust.
   Metodos Luna: luna://app.rustfin.webos.service/start, /stop, /status. */
"use strict";

var Service = require("webos-service");
var childProcess = require("child_process");
var fs = require("fs");
var path = require("path");

var service = new Service("app.rustfin.webos.service");
var child = null;
var startedAt = null;
var lastExit = null;

function binaryCandidates() {
  return [
    path.join(__dirname, "rustfin-webos"),
    "/media/developer/apps/usr/palm/services/app.rustfin.webos.service/rustfin-webos",
    "/usr/palm/services/app.rustfin.webos.service/rustfin-webos"
  ];
}
function findBinary() {
  var candidates = binaryCandidates();
  var i;
  for (i = 0; i < candidates.length; i++) {
    try {
      if (fs.existsSync(candidates[i])) { return candidates[i]; }
    } catch (e) { }
  }
  return null;
}
function isRunning() {
  return !!(child && !child.killed && child.exitCode === null);
}
function startBinary() {
  if (isRunning()) { return { ok: true, alreadyRunning: true, pid: child.pid }; }
  var binary = findBinary();
  if (!binary) {
    return { ok: false, error: "binario rustfin-webos nao encontrado no pacote" };
  }
  try { fs.chmodSync(binary, 493); } catch (e) { }
  var dataDir = "/media/developer/temp/rustfin-webos";
  try {
    if (!fs.existsSync("/media/developer/temp")) {
      fs.mkdirSync("/media/developer/temp");
    }
    if (!fs.existsSync(dataDir)) { fs.mkdirSync(dataDir); }
  } catch (e) { dataDir = path.dirname(binary); }
  child = childProcess.spawn(binary, ["--data-dir", dataDir], {
    cwd: path.dirname(binary),
    env: process.env,
    stdio: "ignore",
    detached: false
  });
  startedAt = Date.now();
  child.on("exit", function (code, signal) {
    lastExit = { code: code, signal: signal, at: Date.now() };
    child = null;
  });
  child.on("error", function (err) {
    lastExit = { code: null, signal: null, at: Date.now(), error: String(err) };
    child = null;
  });
  return { ok: true, alreadyRunning: false, pid: child.pid };
}
function stopBinary() {
  if (!isRunning()) { return { ok: true, alreadyStopped: true }; }
  try { child.kill("SIGTERM"); } catch (e) { }
  return { ok: true, alreadyStopped: false };
}

service.register("start", function (message) {
  var result = startBinary();
  message.respond({
    returnValue: result.ok,
    alreadyRunning: !!result.alreadyRunning,
    pid: result.pid || null,
    errorText: result.error || undefined
  });
});
service.register("stop", function (message) {
  var result = stopBinary();
  message.respond({ returnValue: result.ok, alreadyStopped: !!result.alreadyStopped });
});
service.register("status", function (message) {
  message.respond({
    returnValue: true,
    running: isRunning(),
    pid: isRunning() ? child.pid : null,
    startedAt: startedAt,
    lastExit: lastExit,
    binary: findBinary()
  });
});

/* Sobe junto com o servico, para a interface responder rapido ao abrir. */
startBinary();
