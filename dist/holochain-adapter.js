(function () {
  "use strict";

  var CLIENT_MODULE = "https://esm.sh/@holochain/client@0.21.0";
  var ZOME = "files";
  var ROLE = "kinspace";
  var clientPromise;

  function getClientModule() {
    if (!clientPromise) clientPromise = import(CLIENT_MODULE);
    return clientPromise;
  }

  function provisionedCell(appInfo) {
    var roles = appInfo && appInfo.cell_info || {};
    var cells = roles[ROLE] || [];
    var cell = cells.find(function (item) { return item && (item.type === "provisioned" || item.type === "Provisioned") && item.value && item.value.cell_id; });
    if (!cell) throw new Error("Connected app has no provisioned Kinspace cell. Install the Kinspace hApp first.");
    return { cellId: cell.value.cell_id };
  }

  async function connect() {
    var module = await getClientModule();
    var appWs = await module.AppWebsocket.connect();
    try {
      var info = await appWs.appInfo();
      if (!info) throw new Error("The connected runtime did not return hApp information.");
      var cell = provisionedCell(info);
      var provenance = cell.cellId[1];
      async function call(fnName, payload) {
        return appWs.callZome({ cell_id: cell.cellId, zome_name: ZOME, fn_name: fnName, provenance: provenance, payload: payload });
      }
      return {
        appId: info.installed_app_id,
        agentKey: module.encodeHashToBase64(provenance),
        listFiles: function () { return call("list_files", null); },
        publishFile: function (metadata) { return call("publish_file", metadata); },
        close: function () { return appWs.client.close(); }
      };
    } catch (error) {
      await appWs.client.close();
      throw error;
    }
  }

  window.KinspaceHolochain = { connect: connect };
})();
