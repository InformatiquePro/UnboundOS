const USB = Object.freeze({ vendorId: 0x0483, productId: 0xa292, get: [1, 2, 3, 4], transferBlock: 5, app: 0x10, script: 0x11, nwa: 0x12, nwaPlace: 0x13, files: 0x14, appFast: 0x15, filesFast: 0x16, initTheme: 0x17, theme: 0x18, themeFast: 0x19 });
const STATUS = Object.freeze({ 0: "Terminé", 1: "Paquet invalide", 2: "Adresse refusée", 3: "Commande non supportée", 4: "Écriture impossible", 5: "Paquet reçu", 6: "Effacement · adresse invalide", 7: "Effacement · contrôleur OSPI occupé", 8: "Effacement · transfert OSPI en erreur", 9: "Effacement · Flash encore occupée", 10: "Effacement · commande Flash refusée", 11: "Programmation · adresse invalide", 12: "Programmation · contrôleur OSPI occupé", 13: "Programmation · transfert OSPI en erreur", 14: "Programmation · Flash encore occupée", 15: "Programmation · commande Flash refusée", 16: "NWA · stockage occupé ou insuffisant", 17: "NWA · ELF ou relocation invalide", 18: "NWA · symbole non supporté", 19: "NWA · mémoire RAM insuffisante", 20: "NWA · écriture Flash échouée", 21: "NWA · débordement d’adresse", 22: "NWA · emplacement réservé", 23: "Thème · emplacement réservé", 24: "Thème · espace insuffisant", 25: "Thème · bundle invalide", 26: "Script · nom ou contenu invalide", 27: "Script · espace de stockage insuffisant" });
const $ = (id) => document.getElementById(id);
let device = null;
let endpoints = null;
let transferBlockSize = 64;

function log(message) { $("log").textContent = `${new Date().toLocaleTimeString()} · ${message}\n${$("log").textContent}`; }
function setNotice(message, error = false) { $("notice").textContent = message; $("notice").classList.toggle("error", error); }
function setProgress(percent, label) { $("progress").value = percent; $("progress-percent").textContent = `${percent} %`; $("progress-label").textContent = label; }
function parseAddress(value) { const address = Number(value); return Number.isSafeInteger(address) ? address : null; }
function selectedFile(id) { return $(id).files?.[0] ?? null; }
function updateButtons() { const connected = Boolean(device); $("send-app").disabled = !(connected && selectedFile("app-file")); $("send-script").disabled = !(connected && selectedFile("script-file")); $("send-nwa").disabled = !(connected && selectedFile("nwa-file")); $("send-theme").disabled = !(connected && selectedFile("theme-file")); }

async function connect() {
  if (!navigator.usb) throw new Error("WebUSB n’est pas disponible. Utilisez Chrome ou Chromium en HTTPS.");
  device = await navigator.usb.requestDevice({ filters: [{ vendorId: USB.vendorId, productId: USB.productId }] });
  await device.open();
  if (device.configuration === null) await device.selectConfiguration(1);
  const selected = device.configuration?.interfaces
    .map((usbInterface) => ({ interfaceNumber: usbInterface.interfaceNumber, alternate: usbInterface.alternates.find((candidate) => candidate.endpoints.some((endpoint) => endpoint.direction === "in") && candidate.endpoints.some((endpoint) => endpoint.direction === "out")) }))
    .find((candidate) => candidate.alternate);
  if (!selected?.alternate) throw new Error("Interface USB UnboundOS introuvable.");
  const { interfaceNumber, alternate } = selected;
  const inEndpoint = alternate.endpoints.find((endpoint) => endpoint.direction === "in");
  const outEndpoint = alternate.endpoints.find((endpoint) => endpoint.direction === "out");
  if (!inEndpoint || !outEndpoint) throw new Error("Endpoints bulk introuvables.");
  endpoints = {
    interfaceNumber,
    inEndpoint: inEndpoint.endpointNumber,
    outEndpoint: outEndpoint.endpointNumber,
    outPacketSize: outEndpoint.packetSize,
    inPacketSize: inEndpoint.packetSize,
  };
  log(`USB · interface ${interfaceNumber} · OUT ${outEndpoint.endpointNumber}/${outEndpoint.packetSize} · IN ${inEndpoint.endpointNumber}/${inEndpoint.packetSize}`);
  await device.claimInterface(endpoints.interfaceNumber);
  const values = await Promise.all(USB.get.map((request) => readInfo(request)));
  transferBlockSize = await readTransferBlockSize();
  ["version", "os", "abi", "hardware"].forEach((id, index) => { $(id).textContent = values[index]; });
  setNotice("Calculatrice connectée."); log(`Connectée · ${values[1]} ${values[0]} · blocs ${transferBlockSize} octets`); updateButtons();
}

async function readInfo(request) {
  const result = await device.controlTransferIn({ requestType: "vendor", recipient: "device", request, value: 0, index: 0 }, 64);
  if (result.status !== "ok") throw new Error(`Lecture GET_${request} impossible.`);
  return new TextDecoder().decode(result.data);
}

async function readTransferBlockSize() {
  try {
    const value = Number.parseInt(await readInfo(USB.transferBlock), 10);
    return value >= 64 && value <= 256 && value % 64 === 0 ? value : 64;
  } catch (_) {
    return 64;
  }
}

function makeHeader(command, address, length) { const header = new ArrayBuffer(9); const view = new DataView(header); view.setUint8(0, command); view.setUint32(1, address, true); view.setUint32(5, length, true); return new Uint8Array(header); }
function validateRange(address, length, start, end) { return address !== null && address >= start && address + length <= end && address % 0x10000 === 0 && length > 0 && length % 0x10000 === 0; }
async function usbStep(operation, label) {
  const timeout = new Promise((_, reject) => setTimeout(() => reject(new Error(`${label} · délai dépassé après 15 s`)), 15000));
  return Promise.race([operation, timeout]);
}
async function sendPayload(command, address, payload, label) {
  if (!device || !endpoints) throw new Error("Connectez d’abord la calculatrice.");
  const maxPacketSize = endpoints.outPacketSize;
  if (!Number.isInteger(maxPacketSize) || maxPacketSize < 1 || maxPacketSize > 64) throw new Error(`Taille USB OUT inattendue : ${maxPacketSize} octets. Reflashez d’abord un kernel Full-Speed.`);
  const fastCommand = command === USB.app ? USB.appFast : command === USB.files ? USB.filesFast : command === USB.theme ? USB.themeFast : null;
  const useFastTransfer = fastCommand !== null && transferBlockSize > maxPacketSize;
  const blockSize = useFastTransfer ? transferBlockSize : maxPacketSize;
  const transferCommand = useFastTransfer ? fastCommand : command;
  let offset = 0; let block = 0; let lastLoggedPercent = -1;
  setProgress(0, `${label} · connexion USB`);
  log(`${label} · ${payload.byteLength} octets`);
  while (offset < payload.byteLength) {
    const headerSize = offset === 0 ? 9 : 0;
    const payloadSize = blockSize - headerSize;
    const chunk = payload.slice(offset, Math.min(offset + payloadSize, payload.byteLength));
    const packet = offset === 0 ? join(makeHeader(transferCommand, address, payload.byteLength), new Uint8Array(chunk)) : new Uint8Array(chunk);
    const queued = offset + chunk.byteLength;
    const queuedPercent = Math.min(99, Math.max(1, Math.ceil(queued / payload.byteLength * 100)));
    setProgress(queuedPercent, `${label} · écriture du bloc ${queued.toLocaleString("fr-FR")} / ${payload.byteLength.toLocaleString("fr-FR")} octets`);
    setNotice(`${label} · ${queuedPercent} %`);
    block += 1;
    log(`${label} · bloc ${block} · transferOut (${packet.byteLength} octets)`);
    const result = await usbStep(device.transferOut(endpoints.outEndpoint, packet), `${label} · bloc ${block} · transferOut`);
    if (result.status !== "ok") throw new Error("Le transfert USB a été interrompu.");
    log(`${label} · bloc ${block} · paquet USB accepté, attente confirmation`);
    const response = await usbStep(device.transferIn(endpoints.inEndpoint, 1), `${label} · bloc ${block} · ACK`);
    const status = response.data?.getUint8(0);
    if (useFastTransfer && status !== 0) throw new Error(STATUS[status] ?? `Statut USB ${status}.`);
    if (!useFastTransfer && status !== 5 && status !== 0) throw new Error(STATUS[status] ?? `Statut USB ${status}.`);
    log(`${label} · bloc ${block} · réception confirmée (${STATUS[status]})`);
    if (!useFastTransfer && status === 5) {
      const completion = await usbStep(device.transferIn(endpoints.inEndpoint, 1), `${label} · bloc ${block} · écriture Flash`);
      const completionStatus = completion.data?.getUint8(0);
      if (completionStatus !== 0) throw new Error(STATUS[completionStatus] ?? `Statut USB ${completionStatus}.`);
      log(`${label} · bloc ${block} · traitement confirmé (${STATUS[completionStatus]})`);
    }
    offset += chunk.byteLength;
    const percent = Math.floor(offset / payload.byteLength * 100);
    setProgress(percent, `${label} · ${offset.toLocaleString("fr-FR")} / ${payload.byteLength.toLocaleString("fr-FR")} octets`);
    setNotice(`${label} · ${percent} %`);
    if (percent >= lastLoggedPercent + 5 || percent === 100) { log(`${label} · ${percent} %`); lastLoggedPercent = percent; }
  }
  setProgress(100, `${label} · transfert terminé`);
  setNotice(`${label} terminé. Redémarrez la calculatrice pour utiliser l’écriture.`); log(`${label} · ${STATUS[0]}`);
}
async function requestNwaPlacement(length) {
  if (!device || !endpoints) throw new Error("Connectez d’abord la calculatrice.");
  const packet = makeHeader(USB.nwaPlace, 0, length);
  setProgress(0, "NWA · recherche d’un emplacement Flash");
  log(`NWA · demande d’emplacement pour ${length.toLocaleString("fr-FR")} octets`);
  const result = await usbStep(device.transferOut(endpoints.outEndpoint, packet), "NWA · réservation");
  if (result.status !== "ok") throw new Error("La demande d’emplacement USB a été interrompue.");
  const received = await usbStep(device.transferIn(endpoints.inEndpoint, 1), "NWA · ACK réservation");
  const receivedStatus = received.data?.getUint8(0);
  if (receivedStatus !== 5) throw new Error(STATUS[receivedStatus] ?? `Statut USB ${receivedStatus}.`);
  const completion = await usbStep(device.transferIn(endpoints.inEndpoint, 5), "NWA · emplacement");
  if (!completion.data || completion.data.byteLength < 5) throw new Error("Réponse d’emplacement NWA incomplète.");
  const completionStatus = completion.data.getUint8(0);
  if (completionStatus !== 22) throw new Error(STATUS[completionStatus] ?? `Statut USB ${completionStatus}.`);
  const address = completion.data.getUint32(1, true);
  log(`NWA · emplacement réservé à 0x${address.toString(16).padStart(8, "0")}`);
  return address;
}
async function requestThemePlacement(length) {
  if (!device || !endpoints) throw new Error("Connectez d’abord la calculatrice.");
  const packet = makeHeader(USB.initTheme, 0, length);
  setProgress(0, "Thème · recherche d’un emplacement Flash");
  log(`Thème · INIT_THEME pour ${length.toLocaleString("fr-FR")} octets`);
  const result = await usbStep(device.transferOut(endpoints.outEndpoint, packet), "Thème · réservation");
  if (result.status !== "ok") throw new Error("La demande d’emplacement du thème a été interrompue.");
  const received = await usbStep(device.transferIn(endpoints.inEndpoint, 1), "Thème · ACK réservation");
  const receivedStatus = received.data?.getUint8(0);
  if (receivedStatus !== 5) throw new Error(STATUS[receivedStatus] ?? `Statut USB ${receivedStatus}.`);
  const completion = await usbStep(device.transferIn(endpoints.inEndpoint, 5), "Thème · emplacement");
  if (!completion.data || completion.data.byteLength < 5) throw new Error("Réponse d’emplacement du thème incomplète.");
  const completionStatus = completion.data.getUint8(0);
  if (completionStatus !== 23) throw new Error(STATUS[completionStatus] ?? `Statut USB ${completionStatus}.`);
  const address = completion.data.getUint32(1, true);
  log(`Thème · emplacement réservé à 0x${address.toString(16).padStart(8, "0")}`);
  return address;
}
function join(first, second) { const result = new Uint8Array(first.byteLength + second.byteLength); result.set(first); result.set(second, first.byteLength); return result; }
function confirmWrite(label) { return window.confirm(`${label}\n\nL’écriture vise uniquement la Flash externe. Continuer ?`); }

async function sendApp() {
  const file = selectedFile("app-file"); const address = parseAddress($("app-address").value); if (!file || address === null) throw new Error("Choisissez un fichier et une adresse valides.");
  const data = await file.arrayBuffer(); const bytes = new Uint8Array(data); if (data.byteLength !== 0x10000 || new TextDecoder().decode(bytes.slice(0, 4)) !== "LCAP" || new DataView(data).getUint32(4, true) !== 2) throw new Error("L’app doit être un secteur de 64 KiB avec un en-tête LCAP schema 2.");
  if (!validateRange(address, data.byteLength, 0x90790000, 0x907a0000)) throw new Error("L’app doit être envoyée à l’emplacement utilisateur réservé 0x90790000; l’adresse de home est protégée.");
  if (confirmWrite("Envoyer cette app ?")) await sendPayload(USB.app, address, data, "App");
}

async function sendScript() {
  const file = selectedFile("script-file"); if (!file) throw new Error("Choisissez un fichier .py.");
  const source = new Uint8Array(await file.arrayBuffer()); if (source.byteLength === 0) throw new Error("Le script est vide.");
  const base = file.name.replace(/\.py$/i, "");
  if (!/^[A-Za-z_][A-Za-z0-9_-]{0,39}$/.test(base)) throw new Error("Le nom doit contenir 1 à 40 lettres, chiffres, tirets ou underscores et ne pas commencer par un chiffre.");
  const name = new TextEncoder().encode(`${base}.py`);
  if (source.byteLength > 32 * 1024 || source.byteLength + name.byteLength + 1 > 32 * 1024 + 44) throw new Error("Le script dépasse la limite de 32 KiB.");
  const payload = new Uint8Array(1 + name.byteLength + source.byteLength); payload[0] = name.byteLength; payload.set(name, 1); payload.set(source, 1 + name.byteLength);
  if (confirmWrite("Envoyer ce script ?")) await sendPayload(USB.script, 0, payload, "Script");
}
async function sendNwa() {
  const file = selectedFile("nwa-file"); if (!file) throw new Error("Choisissez un fichier .nwa."); const data = await file.arrayBuffer(); const bytes = new Uint8Array(data); const view = new DataView(data);
  if (bytes.length < 52 || new TextDecoder().decode(bytes.slice(0, 4)) !== "\x7fELF" || bytes[4] !== 1 || bytes[5] !== 1 || view.getUint16(16, true) !== 1 || view.getUint16(18, true) !== 40) throw new Error("Le fichier doit être un ELF32 ARM relocatable (.nwa).");
  if (data.byteLength > 0x5b0000) throw new Error("Ce fichier NWA est trop volumineux pour le stockage réservé.");
  if (confirmWrite("Installer cette application NWA ?")) {
    const address = await requestNwaPlacement(data.byteLength);
    await sendPayload(USB.files, address, data, "NWA");
  }
}
async function sendTheme() {
  const file = selectedFile("theme-file"); if (!file) throw new Error("Choisissez un fichier .theme ou .themes.");
  const data = await file.arrayBuffer(); const bytes = new Uint8Array(data); const view = new DataView(data);
  const version = bytes.length >= 6 ? view.getUint16(4, true) : 0;
  const validHeader = bytes.length >= 128 && new TextDecoder().decode(bytes.slice(0, 4)) === "LCTH" && [1, 2, 3].includes(version) && view.getUint16(6, true) === 128 && view.getUint32(8, true) === bytes.length && view.getUint32(12, true) === Math.ceil(bytes.length / 0x10000) * 0x10000 && view.getUint16(22, true) === 0;
  if (!validHeader) throw new Error("Le bundle .theme est invalide ou utilise une version non supportée.");
  const maximum = version === 3 ? 0x100000 : 0x10000;
  if (data.byteLength > maximum) throw new Error(`Ce thème dépasse la limite LCTH v${version} de ${(maximum / 1024).toLocaleString("fr-FR")} KiB.`);
  if (version === 2) {
    const scriptOffset = view.getUint32(112, true); const scriptLength = view.getUint32(116, true);
    const hooks = [view.getUint16(120, true), view.getUint16(122, true), view.getUint16(124, true)];
    const validScript = view.getUint8(126) === 1 && view.getUint8(127) === 0 && ((scriptLength === 0 && scriptOffset === 0 && hooks.every((hook) => hook === 0xffff)) || (scriptLength > 0 && scriptOffset % 4 === 0 && scriptOffset >= 128 && scriptOffset + scriptLength <= bytes.length && hooks.some((hook) => hook !== 0xffff)));
    if (!validScript) throw new Error("Le script Rust intégré au thème est invalide.");
  }
  if (version === 3) {
    const launcherOffset = view.getUint32(112, true); const launcherLength = view.getUint32(116, true);
    const validLauncherHeader = view.getUint16(120, true) === 1 && view.getUint16(122, true) === 0 && view.getUint32(124, true) === 0 && launcherOffset >= 128 && launcherLength >= 32 && launcherOffset + launcherLength <= bytes.length && new TextDecoder().decode(bytes.slice(launcherOffset, launcherOffset + 4)) === "LCV3";
    if (!validLauncherHeader) throw new Error("La disposition du lanceur LCTH v3 est invalide.");
    const itemCount = view.getUint16(launcherOffset + 8, true); const itemSize = view.getUint16(launcherOffset + 10, true);
    const scriptOffset = view.getUint32(launcherOffset + 16, true); const scriptLength = view.getUint32(launcherOffset + 20, true);
    const validLauncher = view.getUint16(launcherOffset + 4, true) === 1 && view.getUint16(launcherOffset + 6, true) === 32 && itemCount > 0 && itemCount <= 64 && itemSize === 32 && launcherLength === 32 + itemCount * itemSize && view.getUint16(launcherOffset + 14, true) < itemCount;
    const scriptLast = scriptLength === 0 ? 0 : scriptOffset + scriptLength - 1;
    const validScript = scriptLength === 0 ? scriptOffset === 0 : scriptOffset >= launcherOffset + launcherLength && scriptOffset + scriptLength <= bytes.length && scriptLength <= 0x10000 && Math.floor(scriptOffset / 0x10000) === Math.floor(scriptLast / 0x10000);
    if (!validLauncher || !validScript) throw new Error("Les métadonnées LCTH v3 sont invalides.");
  }
  if (confirmWrite("Installer ce thème ?")) {
    const address = await requestThemePlacement(data.byteLength);
    await sendPayload(USB.theme, address, data, "Thème");
  }
}

async function run(action) { try { await action(); } catch (error) { const message = error instanceof Error ? error.message : "Opération impossible."; setNotice(message, true); $("progress-label").textContent = "Transfert interrompu"; log(message); } }
$("connect").addEventListener("click", () => run(connect)); $("send-app").addEventListener("click", () => run(sendApp)); $("send-script").addEventListener("click", () => run(sendScript)); $("send-nwa").addEventListener("click", () => run(sendNwa)); $("send-theme").addEventListener("click", () => run(sendTheme));
["app-file", "script-file", "nwa-file", "theme-file"].forEach((id) => $(id).addEventListener("change", updateButtons));
