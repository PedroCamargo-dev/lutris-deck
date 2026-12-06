import type { ReactNode } from "react";
import { t } from "../../lib/i18n";
import type { LucideIcon } from "lucide-react";

export function SettingsTabs<T extends string>({
  tabs,
  active,
  onChange,
  trail,
}: {
  tabs: Array<{ id: T; label: string; icon?: LucideIcon }>;
  active: T;
  onChange: (id: T) => void;
  trail?: ReactNode;
}) {
  return (
    <div className="settings-tabs-wrap">
      <div className="settings-tabs" role="tablist" aria-label={t("Seções da configuração")}>
        {tabs.map(({ id, label, icon: Icon }) => (
          <button
            key={id}
            type="button"
            role="tab"
            aria-selected={active === id}
            className="settings-tab"
            data-focusable
            onClick={() => onChange(id)}
          >
            {Icon && <Icon size={15} aria-hidden="true" />}
            {label}
          </button>
        ))}
      </div>
      {trail}
    </div>
  );
}
