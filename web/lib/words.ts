/** `1 question`, `8 questions`. */
export const many = (n: number, what: string) => `${n} ${what}${n === 1 ? '' : 's'}`
