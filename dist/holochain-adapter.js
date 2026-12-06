(function () {
  "use strict";

  var ZOME = "files";
  var ROLE = "kinspace";
  function getClientModule() {
    if (!window.KinspaceHolochainClient) throw new Error("The bundled Holochain client did not load.");
    return window.KinspaceHolochainClient;
  }

  function provisionedCell(appInfo) {
    var roles = appInfo && appInfo.cell_info || {};
    var cells = roles[ROLE] || [];
    var cell = cells.find(function (item) { return item && (item.type === "provisioned" || item.type === "Provisioned") && item.value && item.value.cell_id; });
    if (!cell) throw new Error("Connected app has no provisioned Kinspace cell. Install the Kinspace hApp first.");
    return { cellId: cell.value.cell_id };
  }

  async function connect() {
    var module = getClientModule();
    var appWs = await module.AppWebsocket.connect();
    try {
      var info = await appWs.appInfo();
      if (!info) throw new Error("The connected runtime did not return hApp information.");
      var cell = provisionedCell(info);
      var provenance = cell.cellId[1];
      function hash(value) { return typeof value === "string" ? module.decodeHashFromBase64(value) : value; }
      function b64(value) { return module.encodeHashToBase64(value); }
      function pairs(items, property) {
        return (items || []).map(function (item) {
          var result = Object.assign({}, item[1]);
          result[property] = b64(item[0]);
          return result;
        });
      }
      async function call(fnName, payload) {
        return appWs.callZome({ cell_id: cell.cellId, zome_name: ZOME, fn_name: fnName, provenance: provenance, payload: payload });
      }
      return {
        appId: info.installed_app_id,
        agentKey: module.encodeHashToBase64(provenance),
        listFiles: function () {
          return call("list_files", null).then(function (items) {
            return (items || []).map(function (item) {
              item.manifest.ownerKey = b64(item.manifest.owner);
              item.manifest.name = item.name;
              item.manifest.mime_type = item.mime_type;
              item.manifest.size = item.size;
              item.manifest.content_hash = item.content_hash;
              return { actionHash: b64(item.action_hash), manifest: item.manifest };
            });
          });
        },
        listSpaces: function () { return call("list_spaces", null).then(function (items) { return pairs(items, "actionHash").map(function (item) { item.ownerKey = b64(item.owner); return item; }); }); },
        createSpace: function (input) { return call("create_space", input).then(b64); },
        rotateSpaceEpoch: function (input) { return call("rotate_space_epoch", { space_hash: hash(input.space_hash) }).then(b64); },
        inviteMember: function (input) { return call("invite_member", Object.assign({}, input, { space_hash: hash(input.space_hash), invitee: hash(input.invitee) })); },
        listMyInvites: function () { return call("list_my_invites", null).then(function (items) { return pairs(items, "actionHash"); }); },
        acceptInvite: function (input) { return call("accept_invite", { invite_hash: hash(input.invite_hash) }).then(b64); },
        listMembers: function (input) {
          return call("list_members", Object.assign({}, input, { space_hash: hash(input.space_hash) })).then(function (items) {
            return pairs(items, "membershipHash").map(function (item) { item.memberKey = b64(item.member); return item; });
          });
        },
        publishEncryptionKey: function () {
          return call("publish_encryption_key", null).then(function (record) { return { keyHash: b64(record.action_hash), key: record.key }; });
        },
        getEncryptionKey: function (agent) {
          return call("get_encryption_key", hash(agent)).then(function (record) { return record ? { keyHash: b64(record.action_hash), key: record.key } : null; });
        },
        initializeSpaceKey: function (input) { return call("initialize_space_key", Object.assign({}, input, { space_hash: hash(input.space_hash) })); },
        shareSpaceKey: function (input) { return call("share_space_key", Object.assign({}, input, { space_hash: hash(input.space_hash), sender_membership: hash(input.sender_membership), recipient_membership: hash(input.recipient_membership), recipient_key_hash: hash(input.recipient_key_hash), recipient: hash(input.recipient) })); },
        ingestMySpaceKeys: function () { return call("ingest_my_space_keys", null); },
        uploadFile: function (input) { return call("upload_file", Object.assign({}, input, { space_hash: hash(input.space_hash), membership_hash: hash(input.membership_hash) })).then(b64); },
        downloadFile: function (input) { return call("download_file", { manifest_hash: hash(input.manifest_hash) }); },
        close: function () { return appWs.client.close(); }
      };
    } catch (error) {
      await appWs.client.close();
      throw error;
    }
  }

  window.KinspaceHolochain = { connect: connect };
})();
