import type { PDFDocumentProxy } from "pdfjs-dist";
import * as pdfjs from "pdfjs-dist";
import pdfWorkerUrl from "pdfjs-dist/build/pdf.worker.min?url";
import { useEffect, useState } from "react";

pdfjs.GlobalWorkerOptions.workerSrc = pdfWorkerUrl;

/**
 * Opens a PDF with pdf.js from its URL or its bytes, and closes it again when the source changes
 * or the component goes. `null` while there's no source or it's still opening; `error` says why it
 * couldn't open, in pdf.js's words or else `fallbackError`.
 */
export function usePdfDocument(
    source: string | ArrayBuffer | null | undefined,
    fallbackError: string,
): { pdf: PDFDocumentProxy | null; error: string | null } {
    const [pdf, setPdf] = useState<PDFDocumentProxy | null>(null);
    const [error, setError] = useState<string | null>(null);

    useEffect(() => {
        setPdf(null);
        setError(null);
        if (!source) return;

        let cancelled = false;
        // pdf.js takes over the bytes it's given, so it gets a copy and the caller keeps theirs.
        const loadingTask = pdfjs.getDocument(
            typeof source === "string"
                ? { url: source }
                : { data: new Uint8Array(source.slice(0)) },
        );

        loadingTask.promise
            .then((loaded) => {
                if (!cancelled) setPdf(loaded);
            })
            .catch((loadError: unknown) => {
                if (!cancelled) {
                    setError(loadError instanceof Error ? loadError.message : fallbackError);
                }
            });

        return () => {
            cancelled = true;
            void loadingTask.destroy();
        };
    }, [source, fallbackError]);

    return { pdf, error };
}
