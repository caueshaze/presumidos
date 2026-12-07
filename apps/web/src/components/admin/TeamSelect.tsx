import { useEffect, useState } from "react";
import { api } from "@/lib/api";
import { formatSelectionLabel, getSelectionGroups, isKnownSelection } from "@/lib/selections";
import { Select } from "@/components/ui/field";

export function TeamSelect({
  value,
  onChange,
  ariaLabel,
}: {
  value: string;
  onChange: (value: string) => void;
  ariaLabel?: string;
}) {
  const [catalogTeams, setCatalogTeams] = useState<{ id: string; name: string }[]>([]);
  useEffect(() => {
    let alive = true;
    api
      .get<{ id: string; name: string }[]>("/admin/catalog-entities?kind=team")
      .then((teams) => {
        if (alive && Array.isArray(teams)) setCatalogTeams(teams);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, []);

  const groups = getSelectionGroups();
  const extraTeams = catalogTeams.filter((team) => !isKnownSelection(team.name));
  const unknown = value !== "" && !isKnownSelection(value) && !extraTeams.some((team) => team.name === value);

  return (
    <Select value={value} onChange={(e) => onChange(e.target.value)} aria-label={ariaLabel}>
      <option value="">Selecione a seleção ou time</option>
      {unknown && <option value={value}>{formatSelectionLabel(value)}</option>}
      <optgroup label="Seleções">
        {groups.teams.map((selection) => (
          <option key={selection.key} value={selection.name}>
            {formatSelectionLabel(selection.name)}
          </option>
        ))}
      </optgroup>
      {extraTeams.length > 0 && (
        <optgroup label="Times do catálogo">
          {extraTeams.map((team) => (
            <option key={team.id} value={team.name}>
              {team.name}
            </option>
          ))}
        </optgroup>
      )}
      {groups.placeholders.length > 0 && (
        <optgroup label="Chaves do mata-mata">
          {groups.placeholders.map((selection) => (
            <option key={selection.key} value={selection.name}>
              {formatSelectionLabel(selection.name)}
            </option>
          ))}
        </optgroup>
      )}
    </Select>
  );
}
