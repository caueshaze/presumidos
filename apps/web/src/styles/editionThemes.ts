export interface EditionThemePalette {
  bg: string;
  surface: string;
  primary: string;
  primaryHover: string;
  border: string;
  text: string;
  textMuted: string;
}

export interface EditionThemeDefinition {
  key: string;
  label: string;
  description: string;
  metaColor: string;
  preview: EditionThemePalette;
}

export const EDITION_THEMES: EditionThemeDefinition[] = [
  {
    key: "",
    label: "Padrão Presumidos",
    description: "Identidade visual global do Presumidos.",
    metaColor: "#d9efe0",
    preview: {
      bg: "#F4F7F0",
      surface: "#FFFFFF",
      primary: "#4FBF9F",
      primaryHover: "#A8E6CF",
      border: "#A8E6CF",
      text: "#22302E",
      textMuted: "#6B7A7A",
    },
  },
  {
    key: "grammy",
    label: "Grammy",
    description: "Noite preta e dourado acetinado.",
    metaColor: "#0D0D0D",
    preview: {
      bg: "#0D0D0D",
      surface: "#191714",
      primary: "#C7B27D",
      primaryHover: "#E8D5A3",
      border: "#3D3222",
      text: "#F5EBDD",
      textMuted: "#A49B8C",
    },
  },
  {
    key: "golden-globes",
    label: "Globo de Ouro",
    description: "Azul meia-noite e dourado clássico.",
    metaColor: "#0B101B",
    preview: {
      bg: "#0B101B",
      surface: "#151D2D",
      primary: "#D4AF37",
      primaryHover: "#E8CB70",
      border: "#303B50",
      text: "#F4EBDD",
      textMuted: "#9BA5B7",
    },
  },
];

const THEME_KEYS = new Set(
  EDITION_THEMES.map((t) => t.key).filter((key) => key.length > 0),
);

export function normalizeEditionThemeKey(key: string | null | undefined): string | null {
  if (!key) return null;
  const normalized = key.trim().toLowerCase();
  return THEME_KEYS.has(normalized) ? normalized : null;
}

export function getEditionThemeMetaColor(key: string | null | undefined): string | null {
  const normalized = normalizeEditionThemeKey(key);
  if (!normalized) return null;
  return EDITION_THEMES.find((t) => t.key === normalized)?.metaColor ?? null;
}
