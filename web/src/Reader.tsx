/** The mark of a reader: the left circle is the rules, the right one the model, and the lens is where both agree. */
export function Glyph({ who }: { who: 'rules' | 'model' | 'both' | 'differ' }) {
  const on = (reader: 'rules' | 'model') => who === reader || who === 'both' || who === 'differ'
  return (
    <svg className="glyph" viewBox="0 0 28 18" width="28" height="18" aria-hidden="true">
      <circle className={on('rules') ? 'rules' : 'off'} cx="10" cy="9" r="7.5" />
      <circle className={on('model') ? 'model' : 'off'} cx="18" cy="9" r="7.5" />
      {who === 'both' && <path className="lens" d="M14 2.65a7.5 7.5 0 0 1 0 12.7a7.5 7.5 0 0 1 0-12.7Z" />}
    </svg>
  )
}
