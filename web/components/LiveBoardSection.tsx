'use client'

import { useEngine } from '@/lib/useMachine'
import { Code } from './Code'
import { LiveBoard as Live } from './LiveBoard'
import css from './LiveBoardSection.module.css'

const PROGRAM = `#include "board.h"

int main(void) {
    int row = 16, column = 16;
    int paint = 0;
    while (1) {
        if (BUTTONS & 1) column = column + 1;
        if (BUTTONS & 2) row = row + 1;
        if (BUTTONS & 4) row = row - 1;
        if (BUTTONS & 8) column = column - 1;
        row = row & 31;
        column = column & 31;
        SCREEN[row][column] = 9 + paint / 8 % 7;
        paint = paint + 1;
        sleep_ms(40);
    }
}
`

/** The board on the front page, with the program it runs next to it. */
export function LiveBoard() {
  const { ready } = useEngine()
  return (
    <div className={css.demo}>
      <Code source={PROGRAM} lang="c" label="The program on the board" />
      <div>{ready && <Live source={PROGRAM} lang="c" />}</div>
    </div>
  )
}
