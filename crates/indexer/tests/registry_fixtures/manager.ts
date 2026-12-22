import { AddCommand, RemoveCommand, MoveCommand } from './commands';

const Cmd = { ADD: 'add', REMOVE: 'remove', MOVE: 'move' };

class CommandManager {
  commands = {
    [Cmd.ADD]: AddCommand,
    [Cmd.REMOVE]: RemoveCommand,
    [Cmd.MOVE]: MoveCommand,
  };

  executeCommand(command: string) {
    return new this.commands[command]().execute();
  }
}
