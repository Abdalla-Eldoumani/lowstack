'use client'

import { useEngine } from '@/lib/useMachine'
import { Code } from './Code'
import { LiveBoard as Live } from './LiveBoard'
import css from './LiveBoardSection.module.css'

const PROGRAM = `#include "board.h"

int main(void) {
    unsigned int light = 1;
    while (1) {
        if (BUTTONS & 1) light = light << 1;
        if (BUTTONS & 2) light = light >> 1;
        if (light == 0 || light > 128) light = 1;
        LEDS = light;
        sleep_ms(120);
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
