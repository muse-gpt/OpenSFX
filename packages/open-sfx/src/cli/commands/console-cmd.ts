import type { Cli } from '@wae/commander';

import { renderConsole } from '../../index.js';
import type { ConsoleMixSpec } from '../../index.js';
import { readSpecFile } from '../spec-file.js';
import { emit } from './render-cmd.js';

export function registerConsoleCommand(cli: Cli): void {
    cli.command('console', 'cli.cmd.console')
        .option('--json', 'cli.opt.json')
        .action((options) => {
            const [specFile, out] = options._;
            if (!specFile || !out) {
                console.error('usage: open-sfx console <mix.json> <out.wav>');
                return 2;
            }
            return emit(options, () => renderConsole(readSpecFile<ConsoleMixSpec>(specFile), out));
        });
}
