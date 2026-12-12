import { createCatalog, type CatalogData } from "@handy-computer/models";
import data from "../../../src-tauri/src/catalog/catalog.json";

// Use the same extended catalog for model selection and the native engine.
// JSON imports infer per-model file unions; createCatalog expects CatalogData.
export const catalog = createCatalog(data as unknown as CatalogData);
