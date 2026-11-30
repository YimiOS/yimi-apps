/*
 * Semi 图标库里缺的几个字形，按 Semi 的图标约定手绘补齐：
 *   24×24 viewBox、fill="none"、尺寸跟随 1em、currentColor 着色。
 * 半导体的部分没有 stroke 型图标以外的现成字形，这里统一用 ~1.5 单位描边，
 * 视觉重量与 Semi 的 Stroked 系列接近。
 *
 * 缺失清单：IconCalculator / IconBattery / IconBluetooth（Semi 未提供）。
 */

/** 蓝牙符号：一条折线加两侧短撇，与系统托盘里的字形一致。 */
export function BluetoothGlyph() {
  return (
    <svg viewBox="0 0 24 24" fill="none" width="1em" height="1em" focusable={false} aria-hidden>
      <g stroke="currentColor" strokeWidth={1.5} strokeLinecap="round" strokeLinejoin="round">
        <path d="M7 7.5l10 9L12 21V3l5 4.5-10 9" />
      </g>
    </svg>
  );
}

export function CalculatorGlyph() {
  return (
    <svg viewBox="0 0 24 24" fill="none" width="1em" height="1em" focusable={false} aria-hidden>
      <g stroke="currentColor" strokeWidth={1.5} strokeLinecap="round" strokeLinejoin="round">
        {/* 机身 */}
        <rect x="4.75" y="2.75" width="14.5" height="18.5" rx="2.5" />
        {/* 显示屏 */}
        <rect x="7.5" y="5.5" width="9" height="3.5" rx="1" fill="currentColor" stroke="none" opacity={0.85} />
        {/* 键盘 */}
        <path d="M8 12.5h.01M12 12.5h.01M16 12.5h.01M8 16h.01M12 16h.01M16 16h.01M8 19.5h.01M12 19.5h.01M16 19.5h.01" strokeWidth={2} />
      </g>
    </svg>
  );
}

export interface BatteryGlyphProps {
  /** 0–1 的电量比例 */
  level: number;
}

export function BatteryGlyph({ level }: BatteryGlyphProps) {
  // 电池内腔可用宽度：从 3.2 到 17.8
  const inner = 14.6;
  const clamped = Math.min(Math.max(level, 0), 1);
  const fillW = Math.max(inner * clamped, clamped > 0 ? 1.5 : 0);

  return (
    <svg viewBox="0 0 24 24" fill="none" width="1em" height="1em" focusable={false} aria-hidden>
      <g stroke="currentColor" strokeWidth={1.5} strokeLinecap="round" strokeLinejoin="round">
        <rect x="2.75" y="7.75" width="16.5" height="8.5" rx="2" />
        {/* 正极触点 */}
        <path d="M21.25 11v2" />
      </g>
      {fillW > 0 && (
        <rect x={3.2} y={9.3} width={fillW} height={5.4} rx={1} fill="currentColor" />
      )}
    </svg>
  );
}
