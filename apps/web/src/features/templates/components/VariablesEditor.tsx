import { placeholdersIn } from "../../../services/templatesService";
import type { TemplateVariable } from "../../../types/templates";
import type { VariableSource } from "../templateMeta";

interface VariablesEditorProps {
  body: string;
  variables: TemplateVariable[];
  sources: VariableSource[];
  disabled: boolean;
  onChange: (variables: TemplateVariable[]) => void;
}

/**
 * Maps each Meta placeholder to a friendly label and data source.
 * Business users see "Customer Name"; Meta receives {{1}} with a sample.
 */
export function VariablesEditor({ body, variables, sources, disabled, onChange }: VariablesEditorProps) {
  const indexes = [...new Set(placeholdersIn(body))].sort((a, b) => a - b);
  if (indexes.length === 0) {
    return <p className="muted-note">No variables yet. Use "Insert variable" to personalise the message.</p>;
  }

  function set(index: number, patch: Partial<TemplateVariable>) {
    const existing = variables.find((v) => v.index === index);
    const base: TemplateVariable = existing ?? { index, label: sources[0].label, source: sources[0].source, sample: sources[0].sample };
    const next = { ...base, ...patch };
    onChange([...variables.filter((v) => v.index !== index), next].sort((a, b) => a.index - b.index));
  }

  return (
    <div className="table-wrap">
      <table className="data-table">
        <thead>
          <tr>
            <th scope="col">Placeholder</th>
            <th scope="col">Filled with</th>
            <th scope="col">Sample for Meta review</th>
          </tr>
        </thead>
        <tbody>
          {indexes.map((index) => {
            const v = variables.find((x) => x.index === index);
            return (
              <tr key={index}>
                <td className="mono">{`{{${index}}}`}</td>
                <td>
                  <select
                    className="field-select"
                    aria-label={`Data for {{${index}}}`}
                    disabled={disabled}
                    value={v?.source ?? ""}
                    onChange={(e) => {
                      const s = sources.find((x) => x.source === e.target.value);
                      if (s) set(index, { source: s.source, label: s.label, sample: v?.sample || s.sample });
                    }}
                  >
                    {!v && <option value="">Choose…</option>}
                    {sources.map((s) => (
                      <option key={s.source} value={s.source}>
                        {s.label}
                      </option>
                    ))}
                  </select>
                </td>
                <td>
                  <input
                    className="field-input"
                    aria-label={`Sample for {{${index}}}`}
                    disabled={disabled}
                    value={v?.sample ?? ""}
                    onChange={(e) => set(index, { sample: e.target.value })}
                  />
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
