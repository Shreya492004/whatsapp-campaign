import type { ReactNode } from "react";
import type { Resource } from "../../hooks/useResource";
import { Button } from "./Button";

interface ResourceViewProps<T> {
  resource: Resource<T>;
  loadingLabel?: string;
  children: (data: T) => ReactNode;
}

/** Shows loading and error states, then renders children with the loaded data. */
export function ResourceView<T>({ resource, loadingLabel = "Loading…", children }: ResourceViewProps<T>) {
  if (resource.error) {
    return (
      <div className="alert alert-danger" role="alert">
        {resource.error}{" "}
        <Button size="sm" variant="ghost" onClick={() => void resource.reload()}>
          Try again
        </Button>
      </div>
    );
  }
  if (resource.data === null) {
    return <p className="loading">{loadingLabel}</p>;
  }
  return <>{children(resource.data)}</>;
}
