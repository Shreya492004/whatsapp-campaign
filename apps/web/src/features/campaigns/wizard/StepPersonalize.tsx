import type { MessageTemplate } from "../../../types/templates";
import type { VariableSource } from "../../templates/templateMeta";

interface StepPersonalizeProps {
  template: MessageTemplate;
  sources: VariableSource[];
  variableMap: Record<number, string>;
  onChange: (map: Record<number, string>) => void;
}

/** Maps each template variable to contact data; defaults come from the template. */
export function StepPersonalize({ template, sources, variableMap, onChange }: StepPersonalizeProps) {
  if (template.variables.length === 0) {
    return <p className="step-copy">This template has no variables. Every recipient gets the same message.</p>;
  }
  return (
    <div className="stack">
      <p className="step-copy">Choose which contact data fills each variable. Contacts missing a value get a dash, so pick fields most contacts have.</p>
      <div className="table-wrap">
        <table className="data-table">
          <thead>
            <tr>
              <th scope="col">Variable</th>
              <th scope="col">Template label</th>
              <th scope="col">Fill with</th>
            </tr>
          </thead>
          <tbody>
            {template.variables.map((v) => (
              <tr key={v.index}>
                <td className="mono">{`{{${v.index}}}`}</td>
                <td>{v.label}</td>
                <td>
                  <select
                    className="field-select"
                    aria-label={`Data for {{${v.index}}}`}
                    value={variableMap[v.index] ?? v.source}
                    onChange={(e) => onChange({ ...variableMap, [v.index]: e.target.value })}
                  >
                    {sources.map((s) => (
                      <option key={s.source} value={s.source}>
                        {s.label}
                      </option>
                    ))}
                  </select>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
