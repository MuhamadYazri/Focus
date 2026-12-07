import { contextBridge, ipcRenderer } from "electron";

const focusApi = {
  invoke: (channel: string, args?: unknown) =>
    ipcRenderer.invoke(channel, args),
  on: (channel: string, listener: (payload: unknown) => void) => {
    const wrapped = (_event: Electron.IpcRendererEvent, payload: unknown) => {
      listener(payload);
    };
    ipcRenderer.on(channel, wrapped);
    return () => {
      ipcRenderer.removeListener(channel, wrapped);
    };
  },
  windowMinimize: () => ipcRenderer.invoke("window_minimize"),
  windowClose: () => ipcRenderer.invoke("window_close"),
  openSaveDialog: (defaultPath: string) =>
    ipcRenderer.invoke("dialog_save_backup", { defaultPath }),
  openImportDialog: () => ipcRenderer.invoke("dialog_open_backup"),
  openExternal: (url: string) => ipcRenderer.invoke("open_external", { url }),
};

contextBridge.exposeInMainWorld("focusApi", focusApi);
