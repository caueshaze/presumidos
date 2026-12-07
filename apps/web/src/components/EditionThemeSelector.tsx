import { EDITION_THEMES } from "@/styles/editionThemes";
import { Label, Select } from "@/components/ui/field";

type Props = {
  id?: string;
  label?: string;
  value: string;
  onChange: (themeKey: string) => void;
  disabled?: boolean;
};

export function EditionThemeSelector({
  id = "edition-theme-key",
  label = "Tema visual da edição",
  value,
  onChange,
  disabled = false,
}: Props) {
  const selected =
    EDITION_THEMES.find((item) => item.key === value) ?? EDITION_THEMES[0];

  return (
    <div className="space-y-2">
      <div>
        <Label htmlFor={id}>{label}</Label>
        <Select
          id={id}
          value={selected.key}
          disabled={disabled}
          onChange={(e) => onChange(e.target.value)}
        >
          {EDITION_THEMES.map((item) => (
            <option key={item.key || "default"} value={item.key}>
              {item.label}
              {item.key ? ` (${item.key})` : ""}
            </option>
          ))}
        </Select>
      </div>
      <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-mint/20 bg-card/60 px-3 py-2 text-xs">
        <span className="text-ink-muted">{selected.description}</span>
        <div className="flex items-center gap-1.5" aria-label={`Prévia da paleta ${selected.label}`}>
          {[
            { title: "Background", color: selected.preview.bg },
            { title: "Surface", color: selected.preview.surface },
            { title: "Primary", color: selected.preview.primary },
            { title: "Primary hover", color: selected.preview.primaryHover },
            { title: "Border", color: selected.preview.border },
          ].map((swatch) => (
            <span
              key={swatch.title}
              title={swatch.title}
              className="h-4 w-4 rounded-full border border-white/20 shadow-sm"
              style={{ backgroundColor: swatch.color }}
            />
          ))}
        </div>
      </div>
    </div>
  );
}
