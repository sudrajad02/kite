export interface EnvVariable {
  id: string;
  key: string;
  value: string;
  isSecret: boolean;
}

export interface EnvironmentData {
  slug: string;
  name: string;
  variables: EnvVariable[];
}

export interface EnvironmentSummary {
  slug: string;
  name: string;
  variableCount: number;
  secretCount: number;
}
