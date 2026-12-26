import {defineConfig} from "vite";
import react from "@vitejs/plugin-react";
import {fileURLToPath,URL} from "node:url";

export default defineConfig({
  root:fileURLToPath(new URL("./web",import.meta.url)),
  plugins:[react()],
  build:{
    outDir:fileURLToPath(new URL("../../../dist-fileforge-resume-controls-qa",import.meta.url)),
    emptyOutDir:false,
  },
});
