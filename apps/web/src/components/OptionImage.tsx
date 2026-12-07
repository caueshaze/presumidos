import { useEffect, useState } from "react";
import { ImageOff } from "lucide-react";

export function OptionImage({ assetUrl, imageUrl }: { assetUrl?: string | null; imageUrl?: string | null }) {
  const [fallback, setFallback] = useState(false);
  const [failed, setFailed] = useState(false);
  useEffect(() => { setFallback(false); setFailed(false); }, [assetUrl, imageUrl]);
  const url = fallback ? imageUrl : assetUrl ?? imageUrl;
  if (!url || failed) return <span aria-hidden="true" data-testid="option-image-placeholder" className="flex h-16 w-16 shrink-0 items-center justify-center rounded-xl bg-mint/10 text-ink-muted"><ImageOff className="h-5 w-5" /></span>;
  return <img src={url} alt="" loading="lazy" className="aspect-square h-16 w-16 shrink-0 rounded-xl object-cover ring-1 ring-mint/20" onError={() => {
    if (!fallback && assetUrl && imageUrl) setFallback(true);
    else setFailed(true);
  }} />;
}
