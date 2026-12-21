import i18n from "@/i18n";

/** The largest signature or logo the server accepts (`src/sandbox.rs`): at most this many pixels on a side… */
export const MAX_IMAGE_SIDE = 4000;
/** …and this many in all. */
export const MAX_IMAGE_PIXELS = 4_000_000;

/** The limit in words, for the forms. */
export function imageSizeLimit() {
    return i18n.t("common:images.limit", {
        side: MAX_IMAGE_SIDE,
        megapixels: MAX_IMAGE_PIXELS / 1_000_000,
        // i18n-ignore: a size in figures, the same in every language
        example: "2000 × 2000",
    });
}

/** Whether an image of this size is within the limits. */
export function fitsImageLimits(width: number, height: number) {
    return (
        width <= MAX_IMAGE_SIDE && height <= MAX_IMAGE_SIDE && width * height <= MAX_IMAGE_PIXELS
    );
}

/** The image's width and height, or `null` if the browser can't read it (the server decides then). */
function dimensions(file: File): Promise<{ width: number; height: number } | null> {
    return new Promise((resolve) => {
        const url = URL.createObjectURL(file);
        const image = new Image();
        image.onload = () => {
            URL.revokeObjectURL(url);
            resolve({ width: image.naturalWidth, height: image.naturalHeight });
        };
        image.onerror = () => {
            URL.revokeObjectURL(url);
            resolve(null);
        };
        image.src = url;
    });
}

/** Throws, with a message to show, if the image is larger than the server accepts. */
export async function checkImageSize(file: File, what: string) {
    const size = await dimensions(file);
    if (size && !fitsImageLimits(size.width, size.height)) {
        throw new Error(
            i18n.t("common:images.tooLarge", {
                what,
                width: size.width,
                height: size.height,
                limit: imageSizeLimit(),
            }),
        );
    }
}
