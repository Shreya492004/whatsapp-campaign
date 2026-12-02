/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** Password of the seeded Demo Company accounts (development only). */
  readonly VITE_DEMO_PASSWORD?: string;
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}
