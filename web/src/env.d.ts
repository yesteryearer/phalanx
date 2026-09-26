/// <reference types="vite/client" />

// For tools that read .vue files without Vue's language tools, such as ESLint's type checker. vue-tsc
// reads each component's real types instead.
declare module '*.vue' {
  import type { DefineComponent } from 'vue';
  const component: DefineComponent;
  export default component;
}
