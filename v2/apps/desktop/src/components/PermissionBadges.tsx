import type { Permission } from "../types/plugin";

const PERMISSION_LABELS: Record<string, string> = {
  "fs.read": "读取文件",
  "fs.write": "写入文件",
  "net.http": "网络访问",
  "process.spawn": "启动进程",
  "host.illustrator": "Illustrator",
  "host.photoshop": "Photoshop",
  clipboard: "剪贴板",
  "system.fonts": "系统字体",
  "runtime.download": "引擎下载",
};

interface PermissionBadgesProps {
  permissions: (Permission | string)[];
}

export function PermissionBadges({ permissions }: PermissionBadgesProps) {
  if (permissions.length === 0) return null;

  return (
    <div className="flex flex-wrap gap-1.5">
      {permissions.map((perm) => (
        <span
          key={perm}
          title={perm}
          className="rounded-full bg-[var(--bg-group-elevated)] px-2.5 py-0.5 text-[11px] text-[var(--ink-secondary)] ring-1 ring-[var(--border-group)]"
        >
          {PERMISSION_LABELS[perm] ?? perm}
        </span>
      ))}
    </div>
  );
}
