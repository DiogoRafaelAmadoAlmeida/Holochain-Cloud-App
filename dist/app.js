(function () {
  "use strict";

  var FILES_KEY = "kinspace.files.v1";
  var SPACES_KEY = "kinspace.spaces.v1";
  var FOLDERS_KEY = "kinspace.folders.v1";
  var demoFiles = [
    { id: "demo-1", name: "Field notes — September.pdf", ext: "pdf", size: 4831021, modified: Date.now() - 1000 * 60 * 44, owner: "Alex", spaceId: "studio", folderId: null, starred: true, shared: false, demo: true },
    { id: "demo-2", name: "Shared garden plan.png", ext: "png", size: 12819302, modified: Date.now() - 1000 * 60 * 60 * 5, owner: "Mina", spaceId: "garden", folderId: null, starred: false, shared: true, demo: true },
    { id: "demo-3", name: "Open source roadmap.docx", ext: "docx", size: 842117, modified: Date.now() - 1000 * 60 * 60 * 19, owner: "Rowan", spaceId: "commons", folderId: null, starred: false, shared: true, demo: true },
    { id: "demo-4", name: "Field recordings.wav", ext: "wav", size: 27209491, modified: Date.now() - 1000 * 60 * 60 * 31, owner: "Alex", spaceId: "studio", folderId: null, starred: false, shared: false, demo: true },
    { id: "demo-5", name: "Research archive.zip", ext: "zip", size: 9208123, modified: Date.now() - 1000 * 60 * 60 * 45, owner: "Alex", spaceId: null, folderId: null, starred: false, shared: false, demo: true }
  ];
  var defaultSpaces = [
    { id: "studio", name: "Hearth Studio", description: "Design references and working notes", members: ["Alex", "Mina", "Sage"], color: "mint", icon: "✳", demo: true },
    { id: "commons", name: "Open Source Commons", description: "Shared project material", members: ["Alex", "Rowan", "Mina", "Sage", "Ira"], color: "violet", icon: "⌘", demo: true },
    { id: "garden", name: "Garden Notes", description: "A small shared collection", members: ["Alex", "Mina"], color: "amber", icon: "❋", demo: true }
  ];
  var state = {
    page: "files",
    query: "",
    folderId: null,
    selectedSpace: null,
    files: readJSON(FILES_KEY, demoFiles),
    spaces: readJSON(SPACES_KEY, defaultSpaces),
    folders: readJSON(FOLDERS_KEY, []),
    db: null,
    previewUrl: null,
    menuFileId: null,
    conductor: null,
    syncState: "offline",
    dhtFiles: []
  };
  var dialog = document.getElementById("appDialog");
  var viewRoot = document.getElementById("viewRoot");
  var fileInput = document.getElementById("fileInput");
  var searchInput = document.getElementById("searchInput");
  var dropOverlay = document.getElementById("dropOverlay");

  function readJSON(key, fallback) {
    try {
      var value = window.localStorage.getItem(key);
      return value ? JSON.parse(value) : fallback.map(function (item) { return Object.assign({}, item); });
    } catch (error) {
      return fallback.map(function (item) { return Object.assign({}, item); });
    }
  }
  function saveState() {
    try {
      localStorage.setItem(FILES_KEY, JSON.stringify(state.files));
      localStorage.setItem(SPACES_KEY, JSON.stringify(state.spaces));
      localStorage.setItem(FOLDERS_KEY, JSON.stringify(state.folders));
    } catch (error) {
      toast("Browser storage is full. Some changes may not persist.");
    }
  }
  function escapeHTML(value) {
    return String(value == null ? "" : value).replace(/[&<>"']/g, function (char) {
      return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[char];
    });
  }
  function id() {
    return "ks-" + Math.random().toString(36).slice(2, 9) + Date.now().toString(36).slice(-4);
  }
  function openDatabase() {
    return new Promise(function (resolve, reject) {
      if (!window.indexedDB) { reject(new Error("IndexedDB is unavailable.")); return; }
      var request = indexedDB.open("kinspace-blobs", 1);
      request.onupgradeneeded = function () { request.result.createObjectStore("blobs"); };
      request.onsuccess = function () { state.db = request.result; resolve(request.result); };
      request.onerror = function () { reject(request.error || new Error("Could not open browser storage.")); };
    });
  }
  function writeBlob(fileId, blob) {
    return openDatabase().then(function (db) {
      return new Promise(function (resolve, reject) {
        var tx = db.transaction("blobs", "readwrite");
        tx.objectStore("blobs").put(blob, fileId);
        tx.oncomplete = resolve;
        tx.onerror = function () { reject(tx.error || new Error("Could not save this file in browser storage.")); };
      });
    });
  }
  function readBlob(fileId) {
    return openDatabase().then(function (db) {
      return new Promise(function (resolve, reject) {
        var tx = db.transaction("blobs", "readonly");
        var request = tx.objectStore("blobs").get(fileId);
        request.onsuccess = function () { resolve(request.result || null); };
        request.onerror = function () { reject(request.error || new Error("Could not read this file.")); };
      });
    });
  }
  function removeBlob(fileId) {
    return openDatabase().then(function (db) {
      return new Promise(function (resolve) {
        var tx = db.transaction("blobs", "readwrite");
        tx.objectStore("blobs").delete(fileId);
        tx.oncomplete = resolve;
        tx.onerror = resolve;
      });
    }).catch(function () {});
  }
  function bytes(value) {
    var units = ["B", "KB", "MB", "GB"];
    var amount = Number(value) || 0;
    var unit = 0;
    while (amount >= 1024 && unit < units.length - 1) { amount = amount / 1024; unit++; }
    return (unit === 0 ? amount : amount.toFixed(amount < 10 && unit > 1 ? 1 : 0)) + " " + units[unit];
  }
  function relativeTime(timestamp) {
    var minutes = Math.max(1, Math.floor((Date.now() - timestamp) / 60000));
    if (minutes < 60) return minutes + " min ago";
    var hours = Math.floor(minutes / 60);
    if (hours < 24) return hours + " hr ago";
    var days = Math.floor(hours / 24);
    if (days < 7) return days + " d ago";
    return new Date(timestamp).toLocaleDateString(undefined, { month: "short", day: "numeric" });
  }
  function getSpace(spaceId) {
    return state.spaces.find(function (space) { return space.id === spaceId; }) || null;
  }
  function currentTitle() {
    if (state.selectedSpace && state.page === "files") return (getSpace(state.selectedSpace) || {}).name || "Space files";
    return { files: "My files", shared: "Shared with me", starred: "Starred", spaces: "Spaces", activity: "Activity" }[state.page] || "My files";
  }
  function currentSubtitle() {
    var subtitles = {
      files: "Your working set, stored in this browser demo.",
      shared: "Files another sample agent shared with your profile.",
      starred: "Your quick access collection.",
      spaces: "Separate circles for files, people, and shared context.",
      activity: "A local view of recent sample and browser actions."
    };
    return subtitles[state.page] || subtitles.files;
  }
  function setPage(page) {
    state.page = page;
    state.folderId = null;
    state.selectedSpace = null;
    state.query = "";
    searchInput.value = "";
    document.getElementById("sidebar").classList.remove("open");
    document.getElementById("mobileScrim").classList.remove("visible");
    render();
  }
  function ownerAvatar(owner) {
    var className = owner === "Mina" ? "demo-violet" : owner === "Rowan" ? "demo-amber" : "";
    return '<span class="owner-avatar ' + className + '">' + escapeHTML((owner || "A").slice(0, 1)) + "</span>";
  }
  function iconClass(file) {
    var ext = (file.ext || file.name.split(".").pop() || "").toLowerCase();
    if (["pdf"].includes(ext)) return ["pdf", "PDF"];
    if (["doc", "docx", "txt", "md", "rtf"].includes(ext)) return ["doc", "DOC"];
    if (["png", "jpg", "jpeg", "gif", "webp", "svg"].includes(ext)) return ["image", "IMG"];
    if (["xls", "xlsx", "csv"].includes(ext)) return ["sheet", "XLS"];
    if (["mp4", "mov", "webm"].includes(ext)) return ["video", "VID"];
    if (["mp3", "wav", "m4a", "ogg"].includes(ext)) return ["audio", "AUD"];
    return ["other", ext.slice(0, 3).toUpperCase() || "FILE"];
  }
  function iconHTML(file) {
    var result = iconClass(file);
    return '<span class="file-icon ' + result[0] + '" aria-hidden="true"><span>' + result[1] + "</span></span>";
  }
  function filteredFiles() {
    var items = state.files.slice();
    if (state.page === "shared") items = items.filter(function (file) { return file.shared; });
    if (state.page === "starred") items = items.filter(function (file) { return file.starred; });
    if (state.page === "files") {
      items = items.filter(function (file) { return file.folderId === state.folderId; });
      if (state.selectedSpace) items = items.filter(function (file) { return file.spaceId === state.selectedSpace; });
    }
    var query = state.query.trim().toLowerCase();
    if (query) items = items.filter(function (file) { return file.name.toLowerCase().includes(query); });
    return items.sort(function (a, b) { return b.modified - a.modified; });
  }
  function visibleFolders() {
    if (state.page !== "files") return [];
    return state.folders.filter(function (folder) {
      return folder.parentId === state.folderId && (!state.selectedSpace || folder.spaceId === state.selectedSpace);
    }).filter(function (folder) { return !state.query || folder.name.toLowerCase().includes(state.query.toLowerCase()); });
  }
  function breadcrumbHTML() {
    var chain = [];
    var current = state.folders.find(function (folder) { return folder.id === state.folderId; });
    while (current) {
      chain.unshift(current);
      current = state.folders.find(function (folder) { return folder.id === current.parentId; });
    }
    var base = state.selectedSpace ? (getSpace(state.selectedSpace) || {}).name : "My files";
    var html = '<div class="breadcrumbs"><button data-action="root-folder">' + escapeHTML(base || "Space") + "</button>";
    chain.forEach(function (folder, index) {
      html += '<span aria-hidden="true">/</span>';
      if (index === chain.length - 1) html += "<span>" + escapeHTML(folder.name) + "</span>";
      else html += '<button data-folder="' + escapeHTML(folder.id) + '">' + escapeHTML(folder.name) + "</button>";
    });
    return html + "</div>";
  }
  function folderRow(folder) {
    var space = getSpace(folder.spaceId);
    return '<tr class="file-row folder-row" data-folder-open="' + escapeHTML(folder.id) + '">' +
      '<td><div class="file-name-cell"><span class="file-icon folder-icon" aria-hidden="true"><span></span></span><div><button class="file-name-button" data-folder="' + escapeHTML(folder.id) + '">' + escapeHTML(folder.name) + '</button><div class="file-meta-line"><span class="demo-tag">LOCAL</span></div></div></div></td>' +
      '<td><span class="file-location">' + escapeHTML(space ? space.name : "My files") + '</span></td><td>' + relativeTime(folder.modified) + '</td><td>—</td>' +
      '<td><span class="row-actions"><button class="more-button" data-folder-menu="' + escapeHTML(folder.id) + '" aria-label="Folder options">···</button></span></td></tr>';
  }
  function fileRow(file) {
    var space = getSpace(file.spaceId);
    var owner = file.owner || "Alex";
    return '<tr class="file-row" data-row-file="' + escapeHTML(file.id) + '">' +
      '<td><div class="file-name-cell">' + iconHTML(file) + '<div><div class="file-meta-line"><button class="file-name-button" data-open-file="' + escapeHTML(file.id) + '">' + escapeHTML(file.name) + '</button>' + (file.demo ? '<span class="demo-tag">DEMO</span>' : "") + '</div></div></div></td>' +
      '<td><span class="file-location">' + escapeHTML(space ? space.name : "My files") + '</span></td>' +
      '<td><span class="owner-cell">' + ownerAvatar(owner) + escapeHTML(owner === "Alex" ? "You" : owner + " · demo") + "</span></td>" +
      '<td>' + relativeTime(file.modified) + '</td><td>' + bytes(file.size) + '</td>' +
      '<td><span class="row-actions"><button class="star-button ' + (file.starred ? "starred" : "") + '" data-star="' + escapeHTML(file.id) + '" aria-label="' + (file.starred ? "Remove from starred" : "Add to starred") + '">' + (file.starred ? "★" : "☆") + '</button><button class="more-button" data-file-menu="' + escapeHTML(file.id) + '" aria-label="File options">···</button></span></td></tr>';
  }
  function emptyFilesHTML() {
    var heading = state.query ? "No matching files" : state.page === "starred" ? "Nothing starred yet" : "This space is ready";
    var message = state.query ? "Try another search term." : "Upload a file or create a folder to start building your local collection.";
    return '<div class="empty-state"><strong>' + heading + '</strong><span>' + message + '</span>' + (!state.query && state.page !== "starred" ? '<br><button class="small-button add-button" data-action="upload">Upload a file</button>' : "") + "</div>";
  }
  function filePanel(title, opts) {
    opts = opts || {};
    var files = filteredFiles();
    var folders = visibleFolders();
    var rows = folders.map(folderRow).join("") + files.map(fileRow).join("");
    var content = rows ? '<table class="file-table"><thead><tr><th>NAME</th><th>SPACE</th><th>OWNER</th><th>UPDATED</th><th>SIZE</th><th></th></tr></thead><tbody>' + rows + "</tbody></table>" : emptyFilesHTML();
    return (opts.breadcrumb ? breadcrumbHTML() : "") +
      '<section class="file-panel"><div class="file-panel-head"><div class="file-panel-title"><h2>' + escapeHTML(title) + '</h2><span>' + (files.length + folders.length) + ' items</span></div><div class="file-panel-tools">' +
      (opts.upload === false ? "" : '<button class="small-button" data-action="new-folder"><span>＋</span> Folder</button><button class="small-button add-button" data-action="upload"><span>↑</span> Upload</button>') +
      "</div></div>" + content + "</section>";
  }
  function spaceCard(space, large) {
    var members = (space.members || []).slice(0, 4);
    var count = state.files.filter(function (file) { return file.spaceId === space.id; }).length;
    var avatars = members.map(function (member, index) {
      return '<span class="mini-avatar ' + (index % 3 === 1 ? "av-violet" : index % 3 === 2 ? "av-amber" : index % 3 === 3 ? "av-blue" : "") + '" title="' + escapeHTML(member) + '">' + escapeHTML(member.slice(0, 1)) + "</span>";
    }).join("");
    return '<article class="space-card" data-open-space="' + escapeHTML(space.id) + '"><div class="space-card-top"><span class="space-symbol ' + escapeHTML(space.color || "mint") + '">' + escapeHTML(space.icon || "◫") + '</span><button class="space-overflow" data-space-menu="' + escapeHTML(space.id) + '" aria-label="Space options">···</button></div><h3>' + escapeHTML(space.name) + '</h3><p>' + escapeHTML(space.description || "A shared file space") + '</p><div class="space-card-bottom"><div class="avatar-stack">' + avatars + '</div><span class="space-file-count">' + count + " files · " + members.length + " agents</span></div></article>";
  }
  function spacesStrip() {
    return '<div class="section-heading"><div><h2>Spaces you’re part of</h2><p>Sample circles are local examples, not connected agents.</p></div><button class="text-button" data-page="spaces">View spaces</button></div><div class="space-card-grid">' +
      state.spaces.slice(0, 2).map(function (space) { return spaceCard(space, false); }).join("") +
      '<article class="space-card create-card" data-action="new-space"><span class="create-plus">+</span><span>Create a space</span></article></div>';
  }
  function statsHTML() {
    var personalCount = state.files.filter(function (file) { return !file.spaceId; }).length;
    var bytesTotal = state.files.filter(function (file) { return !file.demo; }).reduce(function (sum, file) { return sum + (file.size || 0); }, 0);
    return '<div class="stat-grid"><div class="stat-card"><span class="stat-icon">▤</span><span><strong>' + state.files.length + '</strong><small>Files in this demo</small></span></div><div class="stat-card"><span class="stat-icon">◫</span><span><strong>' + state.spaces.length + '</strong><small>Spaces in this demo</small></span></div><div class="stat-card"><span class="stat-icon">⌂</span><span><strong>' + bytes(bytesTotal) + '</strong><small>Uploaded here · ' + personalCount + " personal</small></span></div></div>";
  }
  function dhtPanelHTML() {
    if (!state.conductor) return "";
    var rows = state.dhtFiles.map(function (item) {
      var file = item.metadata || item;
      var owner = file.owner ? String(file.owner).slice(0, 12) + "…" : "Agent";
      return '<article class="activity-item"><span class="activity-bullet">◈</span><div><strong>' + escapeHTML(file.name || "Shared file") + '</strong><p>' + escapeHTML(file.mime_type || "application/octet-stream") + " · " + bytes(file.size) + " · " + escapeHTML(owner) + (file.space_id ? " · " + escapeHTML(file.space_id) : "") + '</p><p class="dht-hash">' + escapeHTML(file.content_hash || "") + '</p></div><span class="demo-tag">DHT</span></article>';
    }).join("");
    return '<section class="dht-panel"><div class="section-heading"><div><h2>Public Holochain DHT records</h2><p>Validated metadata records from your connected Kinspace cell. File bytes are not replicated.</p></div><span class="space-file-count">' + state.dhtFiles.length + " records</span></div>" + (rows ? '<div class="activity-list">' + rows + '</div>' : '<div class="empty-state"><strong>No published file metadata yet</strong><span>Choose Add to a space on one of your uploaded files to publish its metadata.</span></div>') + '</section>';
  }
  function overviewHTML() {
    return '<section class="hero-panel"><div class="hero-copy"><span class="hero-kicker"><b></b> HOLOCHAIN APP CONCEPT · LOCAL DEMO</span><h2>Files that move with their people.</h2><p>Kinspace explores a different shape for cloud storage: shared spaces are formed around participating agents, with the app deciding what each space makes public.</p><div class="hero-actions"><button class="button button-mint" data-action="new-space">Create a space</button><button class="hero-link" data-action="network-model">Explore the Holochain model</button></div></div><div class="hero-art" aria-hidden="true"><div class="orbit"><span class="orbit-core">◈</span><span class="orbit-node n1">A</span><span class="orbit-node n2">M</span><span class="orbit-node n3">R</span><span class="orbit-node n4">S</span><span class="orbit-label">sample agents · not connected</span></div></div></section>' +
      statsHTML() + spacesStrip() + filePanel("Recent files", { upload: true }) + dhtPanelHTML();
  }
  function filesPageHTML() {
    if (state.page === "files" && !state.selectedSpace && !state.folderId) return overviewHTML();
    var title = state.page === "shared" ? "Shared files" : state.page === "starred" ? "Starred files" : currentTitle();
    var info = state.page === "shared" ? '<div class="info-strip"><span class="info-strip-icon">◉</span><span><strong>Sample shared files.</strong> In a connected app, access would follow the membership and validation rules defined by its DNA.</span></div>' : "";
    return info + filePanel(title, { breadcrumb: state.page === "files", upload: state.page === "files" }) + (state.page === "files" ? dhtPanelHTML() : "");
  }
  function spacesPageHTML() {
    var visibleSpaces = state.spaces.filter(function (space) {
      return !state.query || (space.name + " " + (space.description || "")).toLowerCase().includes(state.query.toLowerCase());
    });
    return '<div class="page-intro"><h2>Make a space for a circle.</h2><p>In this demo, spaces and membership are stored in this browser. A Holochain app would define how agents join and what shared records each member can validate.</p></div><div class="spaces-page-grid">' +
      (visibleSpaces.length ? visibleSpaces.map(function (space) { return spaceCard(space, true); }).join("") : '<div class="empty-state"><strong>No matching spaces</strong><span>Try another search term.</span></div>') +
      '<article class="space-card create-card" data-action="new-space"><span class="create-plus">+</span><span>Create a space</span></article></div>' +
      '<div class="model-banner"><div><strong>Spaces are a product concept, not live DHT groups yet.</strong><p>Explore the agent-centric model and the boundary between shared metadata and file payloads.</p></div><button class="button button-quiet" data-action="network-model">View model</button></div>';
  }
  function activityPageHTML() {
    var local = state.files.filter(function (file) { return !file.demo; }).slice().sort(function (a, b) { return b.modified - a.modified; }).slice(0, 8);
    var sample = [
      { icon: "↗", color: "violet", title: "Mina shared a sample file with you", detail: "Shared garden plan.png · Garden Notes", time: "5 hr ago" },
      { icon: "✳", color: "", title: "Hearth Studio was updated", detail: "3 sample agents in this space", time: "Yesterday" },
      { icon: "⌘", color: "amber", title: "A sample collection was created", detail: "Open Source Commons · 5 sample agents", time: "2 days ago" }
    ];
    var entries = local.map(function (file) { return { icon: "↑", color: "", title: "You added a file in this browser", detail: file.name, time: relativeTime(file.modified) }; }).concat(sample);
    return '<div class="page-intro"><h2>Recent activity</h2><p>Uploaded files are real browser-local actions. The other entries are clearly marked sample activity.</p></div><div class="activity-list">' +
      entries.map(function (entry, index) {
        return '<article class="activity-item"><span class="activity-bullet ' + escapeHTML(entry.color) + '">' + escapeHTML(entry.icon) + '</span><div><strong>' + escapeHTML(entry.title) + '</strong><p>' + escapeHTML(entry.detail) + (index >= local.length ? ' <span class="demo-tag">SAMPLE</span>' : "") + '</p></div><span class="activity-time">' + escapeHTML(entry.time) + "</span></article>";
      }).join("") + "</div>";
  }
  function render() {
    document.getElementById("pageTitle").textContent = currentTitle();
    document.title = currentTitle() + " — Kinspace";
    document.querySelectorAll(".nav-item[data-page]").forEach(function (button) {
      button.classList.toggle("active", button.getAttribute("data-page") === state.page && !state.selectedSpace);
    });
    document.getElementById("sharedCount").textContent = String(state.files.filter(function (file) { return file.shared; }).length);
    var status = document.getElementById("conductorStatus");
    var workspaceMode = document.getElementById("workspaceMode");
    var connectorButton = document.querySelector('[data-action="connect-conductor"]');
    if (status) status.textContent = state.conductor ? "Connected · " + state.dhtFiles.length + " DHT records" : "Not connected";
    if (workspaceMode) workspaceMode.textContent = state.conductor ? "Holochain connected" : "Browser demo";
    if (connectorButton) {
      connectorButton.textContent = state.conductor ? "Refresh DHT records" : "Connect conductor";
      connectorButton.setAttribute("data-action", state.conductor ? "refresh-dht" : "connect-conductor");
    }
    viewRoot.innerHTML = state.page === "spaces" ? spacesPageHTML() : state.page === "activity" ? activityPageHTML() : filesPageHTML();
  }
  function toast(message) {
    var region = document.getElementById("toastRegion");
    var item = document.createElement("div");
    item.className = "toast";
    item.innerHTML = '<span class="toast-mark">✓</span><span>' + escapeHTML(message) + "</span>";
    region.appendChild(item);
    window.setTimeout(function () { item.remove(); }, 3300);
  }
  function dialogFrame(title, description, body) {
    dialog.innerHTML = '<div class="dialog-head"><div><h2 id="dialogTitle">' + escapeHTML(title) + '</h2><p>' + escapeHTML(description || "") + '</p></div><button class="dialog-close" data-action="close-dialog" aria-label="Close dialog">×</button></div><div class="dialog-body">' + body + "</div>";
    if (!dialog.open) dialog.showModal();
  }
  function openForm(kind, options) {
    options = options || {};
    var title = kind === "folder" ? "Create a folder" : kind === "space" ? "Create a space" : kind === "rename" ? "Rename file" : "Share with a space";
    var description = kind === "folder" ? "Keep related files together in this browser." : kind === "space" ? "Create a local sample space for this demo." : kind === "rename" ? "Update the name shown in your browser." : "Choose where this file should appear in the demo.";
    var label = kind === "space" ? "Space name" : kind === "rename" ? "File name" : kind === "share" ? "Choose a space" : "Folder name";
    var input = kind === "share" ? '<select class="dialog-select" name="spaceId" required>' + state.spaces.map(function (space) { return '<option value="' + escapeHTML(space.id) + '">' + escapeHTML(space.name) + "</option>"; }).join("") + "</select>" : '<input class="dialog-input" name="name" required maxlength="90" value="' + escapeHTML(options.value || "") + '" placeholder="' + (kind === "space" ? "e.g. Research circle" : kind === "folder" ? "e.g. References" : "File name") + '">';
    var warning = kind === "share" ? '<div class="dialog-warning"><b>ⓘ</b><span>' + (state.conductor ? 'This publishes the filename, file size, content hash, and space label to the public DHT. File bytes are not sent.' : 'Local demo only until a Holochain conductor is connected. No invitation is sent.') + '</span></div>' : kind === "space" ? '<p class="dialog-help">This creates a local demo record. It does not create Holochain membership.</p>' : "";
    var body = '<form id="actionForm" data-kind="' + kind + '"><label class="dialog-label">' + label + "</label>" + input + warning + '<div class="dialog-footer"><button type="button" class="button button-quiet" data-action="close-dialog">Cancel</button><button type="submit" class="button button-primary">' + (kind === "rename" ? "Save name" : kind === "share" ? "Add to space" : "Create") + "</button></div></form>";
    dialogFrame(title, description, body);
  }
  function openModel() {
    var body = '<div class="model-dialog-intro"><span class="info-strip-icon">◈</span><span><strong>This is a front-end demo.</strong> No conductor, Holochain keys, shared DHT, or remote file transfer is connected in this publication.</span></div>' +
      '<div class="model-dialog-list"><div class="model-dialog-row"><span class="model-index">01</span><div><strong>Each agent authors their own history</strong><p>A production app could write ownership, version, and membership actions to an agent’s source chain. The app DNA would set the rules for those records.</p></div></div>' +
      '<div class="model-dialog-row"><span class="model-index">02</span><div><strong>Share selected records through the DHT</strong><p>Holochain peers validate and hold public DHT data. The DNA defines what is published and how peers validate it; a space label alone does not make public DHT data private.</p></div></div>' +
      '<div class="model-dialog-row"><span class="model-index">03</span><div><strong>Keep file bytes on a suitable transport</strong><p>This prototype stores uploaded bytes in this browser’s IndexedDB. A production design should define payload encryption, availability, and peer or blob transfer separately from shared file references.</p></div></div></div>' +
      '<div class="dialog-warning"><b>!</b><span>The sample spaces and collaborators in this demo are illustrative. No content is being replicated to other agents.</span></div>' +
      '<div class="model-dialog-links"><a href="https://developer.holochain.org/build/working-with-data/" target="_blank" rel="noreferrer">Holochain data model ↗</a><a href="https://developer.holochain.org/concepts/4_dht/" target="_blank" rel="noreferrer">How the DHT works ↗</a></div>';
    dialogFrame("A Holochain-shaped storage model", "The production integration boundary behind this interface.", body);
  }
  function openConductorDialog() {
    var paired = Boolean(window.__HC_LAUNCHER_ENV__ || window.__HC_APP_WS_URL__);
    var body = '<div class="model-dialog-intro"><span class="info-strip-icon">◈</span><span><strong>' + (paired ? "Holochain runtime detected." : "This page has no local conductor runtime.") + '</strong> Connect from a UI served by a Holochain runtime with Kinspace installed. The app WebSocket is local to that device.</span></div>' +
      '<p class="dialog-help">The connector uses @holochain/client 0.21, aligned to the released Holochain 0.7 series. A matching Kinspace DNA must be installed. Only file metadata is published; file bytes remain in browser storage.</p>' +
      '<div class="dialog-footer"><button type="button" class="button button-quiet" data-action="close-dialog">Cancel</button><button type="button" class="button button-primary" data-action="do-connect">Connect runtime</button></div>';
    dialogFrame("Connect Holochain", "Connect this UI to its local app interface.", body);
  }
  function connectConductor() {
    var button = dialog.querySelector('[data-action="do-connect"]');
    if (button) { button.disabled = true; button.textContent = "Connecting…"; }
    window.KinspaceHolochain.connect().then(function (connection) {
      return connection.listFiles().then(function (files) {
        state.dhtFiles = files;
        state.conductor = connection;
        return connection;
      }).catch(function (error) {
        connection.close();
        throw error;
      });
    }).then(function (connection) {
      dialog.close();
      render();
      toast("Connected to " + (connection.appId || "Kinspace") + ". DHT file records: " + state.dhtFiles.length + ".");
    }).catch(function (error) {
      if (button) { button.disabled = false; button.textContent = "Try connection again"; }
      var detail = error && error.message ? error.message : "No matching local hApp runtime was found.";
      toast("Could not connect: " + detail);
    });
  }
  function refreshDht() {
    state.conductor.listFiles().then(function (files) {
      state.dhtFiles = files;
      render();
      toast("Loaded " + files.length + " public DHT file records.");
    }).catch(function (error) { toast("DHT read failed: " + (error.message || "check the conductor")); });
  }
  function hashLocalBlob(fileId) {
    return readBlob(fileId).then(function (blob) {
      if (!blob) throw new Error("File bytes are not available in this browser.");
      return blob.arrayBuffer();
    }).then(function (buffer) {
      return crypto.subtle.digest("SHA-256", buffer);
    }).then(function (digest) {
      return "sha256:" + Array.from(new Uint8Array(digest)).map(function (byte) { return byte.toString(16).padStart(2, "0"); }).join("");
    });
  }
  function openPreview(file) {
    readBlob(file.id).then(function (blob) {
      if (state.previewUrl) URL.revokeObjectURL(state.previewUrl);
      state.previewUrl = blob ? URL.createObjectURL(blob) : null;
      var ext = (file.ext || "").toLowerCase();
      var bodyContent;
      if (blob && ["png", "jpg", "jpeg", "gif", "webp", "svg"].includes(ext)) bodyContent = '<img src="' + state.previewUrl + '" alt="' + escapeHTML(file.name) + '">';
      else if (blob && ["mp4", "webm", "mov"].includes(ext)) bodyContent = '<video src="' + state.previewUrl + '" controls></video>';
      else if (blob && ext === "pdf") bodyContent = '<iframe title="' + escapeHTML(file.name) + '" src="' + state.previewUrl + '"></iframe>';
      else bodyContent = '<div class="preview-placeholder">' + iconHTML(file) + "<h3>" + escapeHTML(file.name) + "</h3><p>" + (blob ? "This file is stored in this browser. Use Download to open it with a compatible app." : "Illustrative sample file: its content is not included in the demo.") + "</p></div>";
      var body = '<div class="preview-box">' + bodyContent + '</div><div class="preview-details"><span>' + escapeHTML(getSpace(file.spaceId) ? getSpace(file.spaceId).name : "My files") + "</span><span>" + bytes(file.size) + "</span></div>" +
        '<div class="dialog-footer"><button class="button button-quiet" data-action="share-file" data-id="' + escapeHTML(file.id) + '">Share</button><button class="button button-primary" data-action="download-file" data-id="' + escapeHTML(file.id) + '">Download</button></div>';
      dialogFrame(file.name, file.demo ? "Illustrative sample · not a real shared file" : "Stored in this browser’s IndexedDB", body);
    }).catch(function () { toast("Could not open this file."); });
  }
  function getFile(fileId) {
    return state.files.find(function (file) { return file.id === fileId; });
  }
  function downloadFile(file) {
    readBlob(file.id).then(function (blob) {
      if (!blob) { toast("Sample file content is illustrative and cannot be downloaded."); return; }
      var url = URL.createObjectURL(blob);
      var link = document.createElement("a");
      link.href = url;
      link.download = file.name;
      document.body.appendChild(link);
      link.click();
      link.remove();
      window.setTimeout(function () { URL.revokeObjectURL(url); }, 1500);
      toast("Downloaded " + file.name);
    }).catch(function () { toast("Could not read this file from browser storage."); });
  }
  function uploadFiles(fileList) {
    var files = Array.from(fileList || []);
    if (!files.length) return;
    Promise.all(files.map(function (file) {
      var fileId = id();
      return writeBlob(fileId, file).then(function () {
        var ext = file.name.includes(".") ? file.name.split(".").pop().toLowerCase() : "";
        state.files.unshift({ id: fileId, name: file.name, ext: ext, size: file.size, modified: Date.now(), owner: "Alex", spaceId: state.selectedSpace || null, folderId: state.folderId || null, starred: false, shared: false, demo: false, mime: file.type || "" });
      });
    })).then(function () {
      saveState();
      render();
      toast(files.length === 1 ? "File added to this browser." : files.length + " files added to this browser.");
    }).catch(function () { toast("Upload failed. Check this browser’s available storage."); });
  }
  function showFileMenu(fileId, button) {
    var file = getFile(fileId);
    if (!file) return;
    var rect = button.getBoundingClientRect();
    var body = '<div class="menu-list"><button data-action="open-from-menu" data-id="' + escapeHTML(fileId) + '">Open preview</button><button data-action="rename-file" data-id="' + escapeHTML(fileId) + '">Rename</button><button data-action="share-file" data-id="' + escapeHTML(fileId) + '">Add to a space</button><button data-action="download-file" data-id="' + escapeHTML(fileId) + '">Download</button><button class="danger-menu" data-action="delete-file" data-id="' + escapeHTML(fileId) + '">Move to trash</button></div>';
    dialogFrame(file.name, "File options", body);
    dialog.style.position = "fixed";
    dialog.style.width = "min(340px, calc(100vw - 32px))";
    dialog.style.maxHeight = "none";
    dialog.style.margin = "0";
    var left = Math.min(window.innerWidth - 350, Math.max(14, rect.right - 320));
    var top = Math.min(window.innerHeight - 250, rect.bottom + 5);
    dialog.style.left = left + "px";
    dialog.style.top = top + "px";
  }
  function resetDialogPosition() {
    dialog.style.position = "";
    dialog.style.width = "";
    dialog.style.maxHeight = "";
    dialog.style.margin = "";
    dialog.style.left = "";
    dialog.style.top = "";
  }
  function handleAction(action, target) {
    var fileId = target.getAttribute("data-id");
    if (action === "upload") {
      if (state.page !== "files") { state.page = "files"; state.selectedSpace = null; state.folderId = null; render(); }
      fileInput.click(); return;
    }
    if (action === "new-folder") { openForm("folder"); return; }
    if (action === "new-space") { openForm("space"); return; }
    if (action === "network-model") { openModel(); return; }
    if (action === "connect-conductor") { openConductorDialog(); return; }
    if (action === "refresh-dht") { refreshDht(); return; }
    if (action === "do-connect") { connectConductor(); return; }
    if (action === "close-dialog") { dialog.close(); resetDialogPosition(); return; }
    if (action === "mobile-menu") { document.getElementById("sidebar").classList.toggle("open"); document.getElementById("mobileScrim").classList.toggle("visible"); return; }
    if (action === "root-folder") { state.folderId = null; render(); return; }
    if (action === "profile") { toast("Local demo profile · no Holochain keys are connected."); return; }
    if (action === "open-from-menu") { dialog.close(); resetDialogPosition(); openPreview(getFile(fileId)); return; }
    if (action === "download-file") { dialog.close(); resetDialogPosition(); downloadFile(getFile(fileId)); return; }
    if (action === "share-file") {
      dialog.close(); resetDialogPosition();
      if (fileId) { state.shareFileId = fileId; openForm("share"); }
      else toast("Select a file to add to a sample space.");
      return;
    }
    if (action === "rename-file") {
      var file = getFile(fileId);
      dialog.close(); resetDialogPosition();
      if (file) { state.renameFileId = fileId; openForm("rename", { value: file.name }); }
      return;
    }
    if (action === "delete-file") {
      var removed = getFile(fileId);
      if (!removed) return;
      state.files = state.files.filter(function (file) { return file.id !== fileId; });
      saveState(); removeBlob(fileId); dialog.close(); resetDialogPosition(); render(); toast("Moved file out of this demo.");
    }
  }
  document.addEventListener("click", function (event) {
    var nav = event.target.closest("[data-page]");
    if (nav) { setPage(nav.getAttribute("data-page")); return; }
    var actionTarget = event.target.closest("[data-action]");
    if (actionTarget) { handleAction(actionTarget.getAttribute("data-action"), actionTarget); return; }
    var star = event.target.closest("[data-star]");
    if (star) {
      var file = getFile(star.getAttribute("data-star"));
      if (file) { file.starred = !file.starred; saveState(); render(); }
      return;
    }
    var fileMenu = event.target.closest("[data-file-menu]");
    if (fileMenu) { showFileMenu(fileMenu.getAttribute("data-file-menu"), fileMenu); return; }
    var openFileButton = event.target.closest("[data-open-file]");
    if (openFileButton) { openPreview(getFile(openFileButton.getAttribute("data-open-file"))); return; }
    var folderButton = event.target.closest("[data-folder]");
    if (folderButton) { state.folderId = folderButton.getAttribute("data-folder"); state.page = "files"; state.selectedSpace = state.selectedSpace; render(); return; }
    var folderOpen = event.target.closest("[data-folder-open]");
    if (folderOpen) { state.folderId = folderOpen.getAttribute("data-folder-open"); state.page = "files"; render(); return; }
    var openSpace = event.target.closest("[data-open-space]");
    if (openSpace) { state.page = "files"; state.selectedSpace = openSpace.getAttribute("data-open-space"); state.folderId = null; render(); return; }
    var sidebarSpace = event.target.closest("[data-space]");
    if (sidebarSpace) { state.page = "files"; state.selectedSpace = sidebarSpace.getAttribute("data-space"); state.folderId = null; render(); return; }
    if (event.target.id === "mobileScrim") { document.getElementById("sidebar").classList.remove("open"); event.target.classList.remove("visible"); }
    if (event.target === dialog) { dialog.close(); resetDialogPosition(); }
  });
  dialog.addEventListener("click", function (event) {
    if (event.target === dialog) { dialog.close(); resetDialogPosition(); }
  });
  dialog.addEventListener("close", function () {
    if (state.previewUrl) { URL.revokeObjectURL(state.previewUrl); state.previewUrl = null; }
    resetDialogPosition();
  });
  dialog.addEventListener("submit", async function (event) {
    if (event.target.id !== "actionForm") return;
    event.preventDefault();
    var form = event.target;
    var data = new FormData(form);
    var kind = form.getAttribute("data-kind");
    var name = String(data.get("name") || "").trim();
    if (kind === "folder" && name) {
      state.folders.push({ id: id(), name: name, parentId: state.folderId, spaceId: state.selectedSpace || null, modified: Date.now() });
      saveState(); dialog.close(); render(); toast("Folder created in this browser."); return;
    }
    if (kind === "space" && name) {
      state.spaces.push({ id: id(), name: name, description: "A local demo space", members: ["Alex"], color: ["mint", "violet", "amber"][state.spaces.length % 3], icon: "◫", demo: false });
      saveState(); dialog.close(); render(); toast("Sample space created locally."); return;
    }
    if (kind === "rename" && name && state.renameFileId) {
      var file = getFile(state.renameFileId);
      if (file) { file.name = name; file.ext = name.includes(".") ? name.split(".").pop().toLowerCase() : file.ext; file.modified = Date.now(); }
      state.renameFileId = null; saveState(); dialog.close(); render(); toast("File name updated."); return;
    }
    if (kind === "share" && state.shareFileId) {
      var shared = getFile(state.shareFileId);
      if (shared) {
        shared.spaceId = String(data.get("spaceId")); shared.shared = true; shared.modified = Date.now();
        if (state.conductor && !shared.demo) {
          try {
            var metadata = { name: shared.name, mime_type: shared.mime || "application/octet-stream", size: shared.size, content_hash: await hashLocalBlob(shared.id), space_id: shared.spaceId };
            await state.conductor.publishFile(metadata);
            state.dhtFiles = await state.conductor.listFiles();
            toast("File metadata published to the public Holochain DHT. Bytes remain on this device.");
          } catch (error) {
            shared.shared = false; shared.spaceId = null;
            toast("DHT publish failed: " + (error.message || "check the installed DNA"));
          }
        } else {
          toast(shared.demo ? "Sample record only; nothing was published." : "Added locally. Connect Holochain to publish metadata.");
        }
      }
      state.shareFileId = null; saveState(); dialog.close(); render();
    }
  });
  fileInput.addEventListener("change", function () { uploadFiles(fileInput.files); fileInput.value = ""; });
  searchInput.addEventListener("input", function () { state.query = searchInput.value; render(); searchInput.focus(); });
  document.addEventListener("keydown", function (event) {
    if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") { event.preventDefault(); searchInput.focus(); }
    if ((event.metaKey || event.ctrlKey) && event.key === "1") { event.preventDefault(); setPage("files"); }
    if (event.key === "Escape") { document.getElementById("sidebar").classList.remove("open"); document.getElementById("mobileScrim").classList.remove("visible"); }
  });
  var dragDepth = 0;
  document.addEventListener("dragenter", function (event) {
    if (!Array.from(event.dataTransfer.types || []).includes("Files")) return;
    dragDepth++;
    dropOverlay.classList.add("visible");
  });
  document.addEventListener("dragleave", function (event) {
    if (!Array.from(event.dataTransfer.types || []).includes("Files")) return;
    dragDepth = Math.max(0, dragDepth - 1);
    if (!dragDepth) dropOverlay.classList.remove("visible");
  });
  document.addEventListener("dragover", function (event) {
    if (Array.from(event.dataTransfer.types || []).includes("Files")) event.preventDefault();
  });
  document.addEventListener("drop", function (event) {
    if (!Array.from(event.dataTransfer.types || []).includes("Files")) return;
    event.preventDefault();
    dragDepth = 0;
    dropOverlay.classList.remove("visible");
    uploadFiles(event.dataTransfer.files);
  });
  render();
})();
