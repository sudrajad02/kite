export type RequestKind = "http" | "sse" | "ws";

export interface KeyValue {
  id: string;
  key: string;
  value: string;
  enabled: boolean;
}

export interface HeaderPair {
  key: string;
  value: string;
}

export type ApiKeyLocation = "header" | "query";

export type AuthConfig =
  | { type: "none" }
  | { type: "bearer"; token: string }
  | { type: "basic"; username: string; password: string }
  | { type: "apiKey"; key: string; value: string; addTo: ApiKeyLocation };

export type MultipartFieldKind = "text" | "file";

export interface MultipartField {
  id: string;
  key: string;
  value: string;
  kind: MultipartFieldKind;
  filePath: string | null;
  contentType: string | null;
  enabled: boolean;
}

export type BodyConfig =
  | { type: "none" }
  | { type: "json"; content: string }
  | { type: "raw"; content: string; contentType: string }
  | { type: "formUrlEncoded"; fields: KeyValue[] }
  | { type: "multipart"; fields: MultipartField[] }
  | { type: "binary"; filePath: string };

export type ProxyConfig =
  | { mode: "system" }
  | { mode: "none" }
  | { mode: "custom"; url: string };

export interface KiteErrorPayload {
  code: string;
  message: string;
}
