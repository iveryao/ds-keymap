import React, { useRef, useState } from "react";
import type { MappingProfile } from "../types";

interface ProfileBarProps {
  profiles: MappingProfile[];
  activeProfileId: string;
  onSwitch: (profileId: string) => void;
  onCreate: (name: string, copyFromActive: boolean) => Promise<void>;
  onRename: (profileId: string, newName: string) => Promise<void>;
  onDelete: (profileId: string) => Promise<void>;
  onExport: () => Promise<void>;
  onImport: (rawJson: string) => Promise<void>;
}

export const ProfileBar: React.FC<ProfileBarProps> = ({
  profiles,
  activeProfileId,
  onSwitch,
  onCreate,
  onRename,
  onDelete,
  onExport,
  onImport,
}) => {
  const [modalMode, setModalMode] = useState<
    "create" | "rename" | "delete" | "import" | null
  >(null);
  const [nameInput, setNameInput] = useState("");
  const [copyCurrent, setCopyCurrent] = useState(true);
  const [pendingImport, setPendingImport] = useState<{
    fileName: string;
    rawJson: string;
  } | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  const activeProfile = profiles.find((p) => p.id === activeProfileId);

  const openCreate = () => {
    setNameInput(`配置 ${profiles.length + 1}`);
    setCopyCurrent(true);
    setModalMode("create");
  };

  const openRename = () => {
    setNameInput(activeProfile?.name ?? "");
    setModalMode("rename");
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = nameInput.trim();
    if (!trimmed) return;
    if (modalMode === "create") {
      await onCreate(trimmed, copyCurrent);
    } else if (modalMode === "rename" && activeProfile) {
      await onRename(activeProfile.id, trimmed);
    }
    setModalMode(null);
  };

  return (
    <div className="profile-bar">
      <label className="profile-label" htmlFor="profile-select">
        配置文件
      </label>
      <select
        id="profile-select"
        className="profile-select"
        value={activeProfileId}
        onChange={(e) => onSwitch(e.target.value)}
      >
        {profiles.map((p) => (
          <option key={p.id} value={p.id}>
            {p.name}
          </option>
        ))}
      </select>

      <button type="button" className="btn btn-subtle" onClick={openCreate}>
        + 新建/另存
      </button>
      <button type="button" className="btn btn-subtle" onClick={openRename}>
        重命名
      </button>
      <button
        type="button"
        className="btn btn-subtle btn-danger-text"
        disabled={profiles.length <= 1}
        title={profiles.length <= 1 ? "至少保留一个默认配置" : "删除当前配置文件"}
        onClick={() => {
          if (activeProfile) {
            setModalMode("delete");
          }
        }}
      >
        删除
      </button>

      <button
        type="button"
        className="btn btn-subtle"
        title="一键导出全部配置与背键暗号到桌面（大帅映射-配置备份.json）"
        onClick={() => void onExport()}
      >
        导出
      </button>
      <button
        type="button"
        className="btn btn-subtle"
        title="从本地 JSON 备份文件导入全部配置"
        onClick={() => fileInputRef.current?.click()}
      >
        导入
      </button>
      <input
        ref={fileInputRef}
        type="file"
        accept=".json,application/json"
        style={{ display: "none" }}
        onChange={(e) => {
          const file = e.target.files?.[0];
          e.target.value = "";
          if (!file) return;
          if (file.size > 1_048_576) {
            setErrorMsg("配置文件体积超过 1MB 上限，已拒绝导入。");
            return;
          }
          void file
            .text()
            .then((rawJson) => {
              setPendingImport({ fileName: file.name, rawJson });
              setModalMode("import");
            })
            .catch(() => {
              setErrorMsg("读取所选文件失败，请确认文件为 UTF-8 编码的 JSON 文件。");
            });
        }}
      />

      {(modalMode === "create" || modalMode === "rename") && (
        <div className="modal-backdrop" onClick={() => setModalMode(null)}>
          <form
            className="modal-card"
            onClick={(e) => e.stopPropagation()}
            onSubmit={(e) => void handleSubmit(e)}
          >
            <h3>{modalMode === "create" ? "新建 / 另存配置文件" : "重命名配置文件"}</h3>
            <input
              type="text"
              className="text-input"
              maxLength={40}
              autoFocus
              value={nameInput}
              onChange={(e) => setNameInput(e.target.value)}
              placeholder="输入配置名称，例如：剪辑模式、日常浏览"
            />
            {modalMode === "create" && (
              <label className="checkbox-row">
                <input
                  type="checkbox"
                  checked={copyCurrent}
                  onChange={(e) => setCopyCurrent(e.target.checked)}
                />
                <span>复制当前配置的按键设置（另存为）</span>
              </label>
            )}
            <div className="modal-actions">
              <button type="button" className="btn btn-subtle" onClick={() => setModalMode(null)}>
                取消
              </button>
              <button type="submit" className="btn btn-primary" disabled={!nameInput.trim()}>
                保存
              </button>
            </div>
          </form>
        </div>
      )}

      {modalMode === "delete" && activeProfile && (
        <div className="modal-backdrop" onClick={() => setModalMode(null)}>
          <div className="modal-card" onClick={(e) => e.stopPropagation()}>
            <h3>确认删除配置文件</h3>
            <p className="muted" style={{ fontSize: 13, lineHeight: 1.5 }}>
              确定删除配置文件「<strong>{activeProfile.name}</strong>」吗？删除后无法撤销。
            </p>
            <div className="modal-actions">
              <button type="button" className="btn btn-subtle" onClick={() => setModalMode(null)}>
                取消
              </button>
              <button
                type="button"
                className="btn btn-power is-running"
                style={{ minWidth: 80, padding: "7px 14px", fontSize: 13 }}
                onClick={() => {
                  const id = activeProfile.id;
                  setModalMode(null);
                  void onDelete(id);
                }}
              >
                确认删除
              </button>
            </div>
          </div>
        </div>
      )}

      {modalMode === "import" && pendingImport && (
        <div
          className="modal-backdrop"
          onClick={() => {
            setModalMode(null);
            setPendingImport(null);
          }}
        >
          <div className="modal-card" onClick={(e) => e.stopPropagation()}>
            <h3>确认导入配置文件</h3>
            <p className="muted" style={{ fontSize: 13, lineHeight: 1.5 }}>
              即将导入「<strong>{pendingImport.fileName}</strong>」，并覆盖当前全部配置文件、动作序列与背键暗号，是否继续？
            </p>
            <div className="modal-actions">
              <button
                type="button"
                className="btn btn-subtle"
                onClick={() => {
                  setModalMode(null);
                  setPendingImport(null);
                }}
              >
                取消
              </button>
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => {
                  const json = pendingImport.rawJson;
                  setModalMode(null);
                  setPendingImport(null);
                  void onImport(json);
                }}
              >
                确认导入
              </button>
            </div>
          </div>
        </div>
      )}

      {errorMsg && (
        <div className="modal-backdrop" onClick={() => setErrorMsg(null)}>
          <div className="modal-card" onClick={(e) => e.stopPropagation()}>
            <h3>无法导入配置</h3>
            <p className="muted" style={{ fontSize: 13, lineHeight: 1.5 }}>
              {errorMsg}
            </p>
            <div className="modal-actions">
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => setErrorMsg(null)}
              >
                知道了
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
