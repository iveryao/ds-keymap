import React, { useState } from "react";
import type { MappingProfile } from "../types";

interface ProfileBarProps {
  profiles: MappingProfile[];
  activeProfileId: string;
  onSwitch: (profileId: string) => void;
  onCreate: (name: string, copyFromActive: boolean) => Promise<void>;
  onRename: (profileId: string, newName: string) => Promise<void>;
  onDelete: (profileId: string) => Promise<void>;
}

export const ProfileBar: React.FC<ProfileBarProps> = ({
  profiles,
  activeProfileId,
  onSwitch,
  onCreate,
  onRename,
  onDelete,
}) => {
  const [modalMode, setModalMode] = useState<"create" | "rename" | null>(null);
  const [nameInput, setNameInput] = useState("");
  const [copyCurrent, setCopyCurrent] = useState(true);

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
          if (activeProfile && window.confirm(`确定删除配置文件「${activeProfile.name}」吗？`)) {
            void onDelete(activeProfile.id);
          }
        }}
      >
        删除
      </button>

      {modalMode && (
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
    </div>
  );
};
