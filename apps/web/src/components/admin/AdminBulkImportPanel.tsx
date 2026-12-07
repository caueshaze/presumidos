import { useRef, useState } from "react";
import { api } from "@/lib/api";
import { useReauth } from "@/hooks/queries";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { ErrorBanner } from "@/components/ui/field";
import type { AdminEventRecord } from "@/types";
import { DecisionsEditor } from "./bulk-import/DecisionsEditor";
import { ChangeList, PreviewDetails } from "./bulk-import/PreviewDetails";
import { inputArtists, type Decisions, type Mode, type Preview, type Report } from "./bulk-import/types";

const MAX_BYTES = 2 * 1024 * 1024;
const base = "/admin/events/bulk-import";
const emptyDecisions = (): Decisions => ({ eventId: null, artists: {} });

export function AdminBulkImportPanel({ events, onApplied, onOpen }: { events?: AdminEventRecord[]; onApplied?: () => void; onOpen: (eventId: string) => void }) {
  const reauth = useReauth();
  const generation = useRef(0);
  const [fileName, setFileName] = useState("");
  const [content, setContent] = useState("");
  const [mode, setMode] = useState<Mode>("merge");
  const [decisions, setDecisions] = useState<Decisions>(emptyDecisions);
  const [preview, setPreview] = useState<Preview | null>(null);
  const [stale, setStale] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const [confirmSync, setConfirmSync] = useState(false);
  const [askingPassword, setAskingPassword] = useState(false);
  const [password, setPassword] = useState("");
  const [report, setReport] = useState<Report | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const invalidate = () => { generation.current += 1; setStale(true); setConfirming(false); setConfirmSync(false); setAskingPassword(false); setPassword(""); setReport(null); };
  const loadFile = async (file?: File) => {
    invalidate(); setError(""); setPreview(null); setContent(""); setFileName(""); setDecisions(emptyDecisions());
    if (!file) return;
    if (!file.name.toLowerCase().endsWith(".json")) { setError("Selecione um arquivo .json."); return; }
    if (file.size > MAX_BYTES) { setError("O arquivo excede o limite de 2 MB."); return; }
    const turn = generation.current;
    try {
      const text = await file.text();
      JSON.parse(text);
      if (turn !== generation.current) return;
      setFileName(file.name); setContent(text);
    } catch { if (turn === generation.current) setError("Não foi possível ler o arquivo: JSON inválido."); }
  };
  const generate = async () => {
    if (!content) return;
    setBusy(true); setError(""); setConfirming(false); setConfirmSync(false); setAskingPassword(false); setPassword(""); setReport(null);
    const turn = ++generation.current;
    try {
      const next = await api.post<Preview>(`${base}/preview`, { content, mode, decisions });
      if (turn === generation.current) { setPreview(next); setStale(false); }
    } catch (err) {
      if (turn === generation.current) { setStale(true); setError(err instanceof Error ? err.message : "Não foi possível gerar a prévia."); }
    } finally { setBusy(false); }
  };
  const apply = async () => {
    if (!preview?.planId || !preview.stateToken || stale || !password || (mode === "sync" && !confirmSync)) return;
    setBusy(true); setError("");
    try {
      await reauth.mutateAsync(password);
      const result = await api.post<Report>(`${base}/apply`, { planId: preview.planId, stateToken: preview.stateToken, confirmSync });
      setReport(result); setConfirming(false); setStale(true); onApplied?.();
    } catch (err) {
      setError(`${err instanceof Error ? err.message : "Não foi possível aplicar o plano."} O JSON e as decisões foram preservados. Gere outra prévia ou consulte o relatório se a resposta foi interrompida.`);
      setStale(true); setConfirming(false);
    } finally { setPassword(""); setAskingPassword(false); setBusy(false); }
  };
  const retrieveReport = async () => {
    if (!preview?.planId) return;
    setBusy(true); setError("");
    try { const result = await api.get<Report>(`${base}/${preview.planId}/report`); setReport(result); setStale(true); onApplied?.(); }
    catch (err) { setError(err instanceof Error ? err.message : "Relatório não encontrado."); }
    finally { setBusy(false); }
  };
  return <Card className="mt-6"><details>
    <summary className="cursor-pointer text-xl font-semibold">Importador universal de eventos</summary>
    <p className="mt-2 text-sm text-ink-muted">Envie um JSON do importador universal, revise o resultado e aplique à revisão de trabalho.</p>
    <label className="mt-4 block text-sm font-semibold">Arquivo JSON<input className="mt-1 block w-full text-sm" type="file" disabled={busy} accept=".json,application/json" onChange={(e) => void loadFile(e.target.files?.[0])} /></label>
    {fileName && <p className="mt-1 text-sm">Arquivo: {fileName}</p>}
    <label className="mt-4 block text-sm font-semibold">Modo de importação<select className="mt-1 w-full rounded-lg border p-2 text-ink" value={mode} disabled={busy} onChange={(e) => { invalidate(); setMode(e.target.value as Mode); }}><option value="merge">Mesclar — preservar itens não mencionados</option><option value="create_only">Criar apenas — preservar registros existentes</option><option value="sync">Sincronizar estrutura — remover itens ausentes da revisão</option></select></label>
    {content && <DecisionsEditor artists={inputArtists(content)} decisions={decisions} events={events} disabled={busy} onChange={(value) => { invalidate(); setDecisions(value); }} />}
    {error && <div className="mt-3"><ErrorBanner>{error}</ErrorBanner></div>}
    <Button className="mt-4" disabled={!content || busy} onClick={() => void generate()}>{preview ? "Gerar nova prévia" : "Gerar prévia"}</Button>
    {preview && <><h3 className="mt-5 text-lg font-semibold">Prévia{stale ? " anterior — gere novamente" : ""}</h3><PreviewDetails preview={preview} />
      {preview.planId && !stale && !report && !confirming && <Button className="mt-4" disabled={busy} onClick={() => setConfirming(true)}>Revisar confirmação</Button>}
      {preview.planId && confirming && !stale && <div className="mt-4 rounded-lg border border-amber-500/60 p-4"><h3 className="font-semibold">Confirmar importação</h3><p className="mt-1 text-sm">Confira as alterações acima. A aplicação modifica a revisão de trabalho{preview.artistWrites.some((a) => a.update) ? " e o catálogo global destacado" : ""}.</p>{preview.changes.some((c) => c.action === "remove") && <><p className="mt-2 font-semibold text-danger">Remoções previstas na revisão:</p><ChangeList changes={preview.changes.filter((c) => c.action === "remove")} /></>}{mode === "sync" && <label className="mt-3 flex gap-2 text-sm"><input type="checkbox" checked={confirmSync} onChange={(e) => setConfirmSync(e.target.checked)} /> Confirmo a sincronização e as remoções indicadas na revisão de trabalho.</label>}{askingPassword && <label className="mt-3 block text-sm font-semibold">Senha de administrador<input className="mt-1 block w-full rounded-lg border bg-card p-2 text-ink" type="password" autoComplete="current-password" value={password} onChange={(e) => setPassword(e.target.value)} /></label>}<div className="mt-3 flex gap-2">{askingPassword ? <Button disabled={busy || !password || (mode === "sync" && !confirmSync)} onClick={() => void apply()}>Autenticar e aplicar</Button> : <Button disabled={busy || (mode === "sync" && !confirmSync)} onClick={() => setAskingPassword(true)}>Confirmar e aplicar</Button>}<Button variant="outline" disabled={busy} onClick={() => { setConfirming(false); setAskingPassword(false); setPassword(""); }}>Voltar</Button></div></div>}
      {preview.planId && !report && <Button className="mt-3" variant="outline" disabled={busy} onClick={() => void retrieveReport()}>Consultar relatório do plano</Button>}
    </>}
    {report && <div className="mt-5 rounded-lg border border-mint/30 p-4" role="status"><h3 className="text-lg font-semibold">Importação aplicada</h3><p className="mt-2 text-sm">{report.categoryCount} categorias · {report.optionCount} opções · {report.artistCount} participantes processados</p><ChangeList changes={report.changes} /><Button className="mt-3" onClick={() => onOpen(report.eventId)}>Abrir evento no construtor</Button></div>}
  </details></Card>;
}
