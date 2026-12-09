interface Props {
  size?: "sm" | "lg";
}

/** 欲しい with a Majorelle offset "print misregistration" and a tiny romaji tag. */
export function Wordmark({ size = "lg" }: Props) {
  const big = size === "lg";
  return (
    <div className="inline-flex flex-col items-center leading-none" aria-label="Hoshii" role="img">
      <span
        aria-hidden
        className={`font-jp font-black tracking-tight text-ink ${big ? "text-7xl" : "text-3xl"}`}
        style={{ textShadow: `${big ? 5 : 2}px ${big ? 5 : 2}px 0 var(--color-majorelle)` }}
      >
        欲しい
      </span>
      <span
        aria-hidden
        className={`mt-2 border-ink bg-ink font-extrabold tracking-[0.4em] text-paper ${
          big ? "border-3 px-2 py-0.5 text-xs" : "hidden"
        }`}
      >
        HOSHII
      </span>
    </div>
  );
}
