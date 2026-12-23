/** The options of a list under the names of their groups. The value of each is its place in the list. */
export function Options({ of }: { of: { group: string; name: string }[] }) {
  return [...new Set(of.map((o) => o.group))].map((group) => (
    <optgroup key={group} label={group}>
      {of.map(
        (o, i) =>
          o.group === group && (
            <option key={i} value={i}>
              {o.name}
            </option>
          ),
      )}
    </optgroup>
  ))
}
