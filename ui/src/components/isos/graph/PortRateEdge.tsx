import React, { useLayoutEffect, useRef, useState } from 'react';
import { BaseEdge, getBezierPath, type EdgeProps } from 'reactflow';

type PortRates = { outputRate?: number; inputRate?: number };

/** Scale density logarithmically, starting at zero for an idle port. */
function dotDensity(rate: number): number {
  const scale = Math.log2(1 + rate);
  return (0.28 * scale) / (4 + scale);
}

export function rateDotPositions(
  length: number,
  outputRate?: number,
  inputRate?: number,
): number[] {
  if (!Number.isFinite(length) || length <= 0) return [];
  const source = dotDensity(outputRate ?? inputRate ?? 0);
  const target = dotDensity(inputRate ?? outputRate ?? 0);
  const slope = (target - source) / length;
  const total = ((source + target) / 2) * length;
  const dots = [];
  // Place each dot at the center of its interval in the integrated density.
  for (let phase = 0.5; phase < total; phase += 1) {
    dots.push((2 * phase) / (source + Math.sqrt(source * source + 2 * slope * phase)));
  }
  return dots;
}

export function PortRateEdge({
  sourceX,
  sourceY,
  targetX,
  targetY,
  sourcePosition,
  targetPosition,
  data,
  style,
  label,
  selected,
  ...props
}: EdgeProps<PortRates>): React.ReactElement {
  const [path, labelX, labelY] = getBezierPath({
    sourceX,
    sourceY,
    targetX,
    targetY,
    sourcePosition,
    targetPosition,
  });
  const pathRef = useRef<SVGPathElement>(null);
  const [length, setLength] = useState(0);
  const hasRate = (data?.outputRate ?? 0) > 0 || (data?.inputRate ?? 0) > 0;
  useLayoutEffect(() => {
    if (hasRate && pathRef.current) {
      setLength(pathRef.current.getTotalLength());
    }
  }, [hasRate, path]);
  const dots = rateDotPositions(length, data?.outputRate, data?.inputRate);
  const dashes = dots.flatMap((position, index) => [
    0.01,
    index + 1 < dots.length ? dots[index + 1] - position - 0.01 : length,
  ]);
  return (
    <>
      <BaseEdge
        {...props}
        label={selected ? label : undefined}
        path={path}
        labelX={labelX}
        labelY={labelY}
        style={style}
      />
      {hasRate && (
        <path
          ref={pathRef}
          aria-hidden="true"
          className="react-flow__edge-path node-graph-rate-path"
          d={path}
          strokeDasharray={dashes.join(' ')}
          strokeDashoffset={dots.length ? -dots[0] : undefined}
          visibility={dots.length ? undefined : 'hidden'}
          strokeLinecap="round"
          pointerEvents="none"
        />
      )}
    </>
  );
}

export const portRateEdgeTypes = { portRate: PortRateEdge };
