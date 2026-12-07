import { ChevronDown } from "lucide-react";
import type { FormEvent } from "react";
import { Card } from "@/components/ui/card";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label, Select } from "@/components/ui/field";
import { PtBrDateTimeInput } from "@/components/PtBrDateTimeInput";

type Props = {
  showAddItemForm: boolean;
  setShowAddItemForm: (fn: (current: boolean) => boolean) => void;
  addItem: (e: FormEvent) => Promise<void>;
  itemKind: "single_choice" | "multiple_choice" | "numeric";
  setItemKind: (value: "single_choice" | "multiple_choice" | "numeric") => void;
  title: string;
  setTitle: (value: string) => void;
  itemGroup: string;
  setItemGroup: (value: string) => void;
  minSelections: string;
  setMinSelections: (value: string) => void;
  maxSelections: string;
  setMaxSelections: (value: string) => void;
  unitLabel: string;
  setUnitLabel: (value: string) => void;
  decimalPlaces: string;
  setDecimalPlaces: (value: string) => void;
  minValue: string;
  setMinValue: (value: string) => void;
  maxValue: string;
  setMaxValue: (value: string) => void;
  lockAt: string;
  setLockAt: (value: string) => void;
  busy: boolean;
};

export function AddItemForm(props: Props) {
  const {
    showAddItemForm, setShowAddItemForm, addItem, itemKind, setItemKind, title, setTitle,
    itemGroup, setItemGroup, minSelections, setMinSelections, maxSelections, setMaxSelections,
    unitLabel, setUnitLabel, decimalPlaces, setDecimalPlaces, minValue, setMinValue,
    maxValue, setMaxValue, lockAt, setLockAt, busy,
  } = props;
  return (
    <Card className="mt-5">
      <button
        type="button"
        className="flex w-full items-center justify-between gap-3 text-left"
        aria-expanded={showAddItemForm}
        onClick={() => setShowAddItemForm((current) => !current)}
      >
        <span>
          <span className="block text-xl font-heading font-semibold">Adicionar pergunta</span>
          <span className="mt-1 block text-sm text-ink-muted">
            Crie uma nova pergunta para este evento
          </span>
        </span>
        <ChevronDown className={`h-5 w-5 shrink-0 text-ink-muted transition-transform ${showAddItemForm ? "rotate-180" : ""}`} />
      </button>
      {showAddItemForm && (
        <form onSubmit={addItem} className="mt-4 flex flex-col gap-3 border-t border-mint/15 pt-4">
          <div>
            <Label htmlFor="item-kind">Tipo da pergunta</Label>
            <Select
              id="item-kind"
              value={itemKind}
              onChange={(e) => setItemKind(e.target.value as "single_choice" | "multiple_choice" | "numeric")}
            >
              <option value="single_choice">Escolha única</option>
              <option value="multiple_choice">Múltipla escolha</option>
              <option value="numeric">Número</option>
            </Select>
          </div>
          <label>
            Pergunta
            <Input value={title} onChange={(e) => setTitle(e.target.value)} required />
          </label>
          <label>
            Grupo / seção <span className="text-ink-muted">(opcional, ex.: Cinema, Séries)</span>
            <Input value={itemGroup} onChange={(e) => setItemGroup(e.target.value)} maxLength={120} />
          </label>
          {itemKind === "multiple_choice" && (
            <>
              <label>
                Mínimo de escolhas
                <Input type="number" min="1" value={minSelections} onChange={(e) => setMinSelections(e.target.value)} required />
              </label>
              <label>
                Máximo de escolhas (opcional)
                <Input type="number" min="1" value={maxSelections} onChange={(e) => setMaxSelections(e.target.value)} />
              </label>
            </>
          )}
          {itemKind === "numeric" && (
            <>
              <label>
                Unidade (opcional)
                <Input value={unitLabel} onChange={(e) => setUnitLabel(e.target.value)} />
              </label>
              <label>
                Casas decimais
                <Input type="number" min="0" max="6" value={decimalPlaces} onChange={(e) => setDecimalPlaces(e.target.value)} required />
              </label>
              <label>
                Valor mínimo (opcional)
                <Input inputMode="decimal" value={minValue} onChange={(e) => setMinValue(e.target.value)} />
              </label>
              <label>
                Valor máximo (opcional)
                <Input inputMode="decimal" value={maxValue} onChange={(e) => setMaxValue(e.target.value)} />
              </label>
            </>
          )}
          <label>
            Fecha palpites em
            <PtBrDateTimeInput value={lockAt} onChange={setLockAt} />
          </label>
          <p className="text-xs text-ink-muted">O resultado aparecerá assim que for definido pelo administrador ou pelo dono do bolão.</p>
          <Button disabled={busy}>Adicionar pergunta</Button>
        </form>
      )}
    </Card>
  );
}
