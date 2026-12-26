import { useEffect, useRef, useState } from 'react'
import { longDay, quarter, times } from './words'

export interface Point {
  day: string
  ratio: number | null
  level: number
  reported?: number
}

const HEIGHT = 260
const PAD = { top: 26, right: 18, bottom: 30, left: 40 }

/** Net debt / EBITDA over time, with the level that the bond allows. Above the level is hatched. */
export function Chart(props: { points: Point[]; day: string; pick: (day: string) => void }) {
  const box = useRef<HTMLDivElement>(null)
  const [width, setWidth] = useState(760)
  const [over, setOver] = useState<number | null>(null)
  useEffect(() => {
    const watch = new ResizeObserver(([entry]) => entry && setWidth(entry.contentRect.width))
    if (box.current) watch.observe(box.current)
    return () => watch.disconnect()
  }, [])
  const { points } = props
  const top = Math.ceil(Math.max(...points.flatMap((p) => [p.ratio ?? 0, p.level])) + 0.4)
  const x = (at: number) => PAD.left + ((at + 0.5) * (width - PAD.left - PAD.right)) / points.length
  const y = (ratio: number) => HEIGHT - PAD.bottom - (Math.max(ratio, 0) / top) * (HEIGHT - PAD.top - PAD.bottom)
  const half = (width - PAD.left - PAD.right) / points.length / 2
  const steps = points.map((p, at) => `${x(at) - half},${y(p.level)} ${x(at) + half},${y(p.level)}`).join(' ')
  const line = points.flatMap((p, at) => (p.ratio === null ? [] : [`${x(at)},${y(p.ratio)}`])).join(' ')
  const at = over ?? points.findIndex((p) => p.day === props.day)
  const shown = points[at]
  const last = points[points.length - 1]!
  return (
    <figure className="chart">
      <div ref={box}>
        <svg
          width={width}
          height={HEIGHT}
          role="img"
          aria-label="Net debt divided by EBITDA for each quarter, and the level that the bond allows"
          onPointerLeave={() => setOver(null)}
        >
          <defs>
            <pattern id="hatch" width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
              <line x1="0" y1="0" x2="0" y2="7" className="hatch" />
            </pattern>
          </defs>
          <polygon
            fill="url(#hatch)"
            points={`${x(0) - half},${PAD.top} ${steps} ${x(points.length - 1) + half},${PAD.top}`}
          />
          {Array.from({ length: top + 1 }, (_, tick) => (
            <g key={tick}>
              <line className="grid" x1={PAD.left} x2={width - PAD.right} y1={y(tick)} y2={y(tick)} />
              <text className="tick" x={PAD.left - 8} y={y(tick) + 4} textAnchor="end">
                {tick}x
              </text>
            </g>
          ))}
          <polyline className="level" points={steps} />
          {/* The first one is the edge around the letters. */}
          {['level-name edge', 'level-name'].map((name) => (
            <text key={name} className={name} x={PAD.left + 4} y={y(points[0]!.level) - 8}>
              Allowed {points[0]!.level.toFixed(2)}x{points[0]!.level !== last.level && `, later ${last.level.toFixed(2)}x`}
            </text>
          ))}
          <polyline className="ratio" points={line} />
          {points.map((p, index) => (
            <g key={p.day}>
              {p.ratio !== null && (
                <circle
                  className={p.day === props.day ? 'dot picked' : p.ratio > p.level ? 'dot above' : 'dot'}
                  cx={x(index)}
                  cy={y(p.ratio)}
                  r={p.day === props.day ? 7 : 5}
                />
              )}
              <text className={p.day === props.day ? 'tick picked' : 'tick'} x={x(index)} y={HEIGHT - 9} textAnchor="middle">
                {width / points.length > 52 || index % 2 === 0 ? quarter(p.day) : ''}
              </text>
              <rect
                className="hit"
                x={x(index) - half}
                y={0}
                width={2 * half}
                height={HEIGHT}
                onPointerEnter={() => setOver(index)}
                onClick={() => props.pick(p.day)}
              />
            </g>
          ))}
        </svg>
      </div>
      {shown && (
        <figcaption aria-live="polite">
          {longDay(shown.day)}: <b>{times(shown.ratio)}</b>, allowed {shown.level.toFixed(2)}x
          {shown.reported !== undefined && `, the company reports ${shown.reported}x`}.
        </figcaption>
      )}
      <details>
        <summary>Show as a table</summary>
        <table>
          <thead>
            <tr>
              <th>Day</th>
              <th className="number">Calculated here</th>
              <th className="number">Reported by the company</th>
              <th className="number">Allowed</th>
            </tr>
          </thead>
          <tbody>
            {points.map((p) => (
              <tr key={p.day}>
                <td>
                  <button className="link" onClick={() => props.pick(p.day)}>
                    {longDay(p.day)}
                  </button>
                </td>
                <td className="number">{times(p.ratio)}</td>
                <td className="number">{p.reported === undefined ? '–' : `${p.reported}x`}</td>
                <td className="number">{p.level.toFixed(2)}x</td>
              </tr>
            ))}
          </tbody>
        </table>
      </details>
    </figure>
  )
}
