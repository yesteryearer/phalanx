"""The command line, ``python -m phalanx_train <command>`` (design-achilles-v0.1 5.1)::

run --preset baseline --set selfplay.full=400 [--name N] [--from RUN] [--games G] [--hours H]
resume RUN [--games G] [--hours H]
stop RUN
status [RUN]
register RUN
ladder MODEL [--rungs 1000,3000] [--pairs P] [--threads T] [--book NAME]
book --name NAME [--run RUN] [--count 300] [--plies 6] [--diogenes 30000] [--window 0.2]
models
presets
config --preset P --set KNOB=VALUE
"""

from __future__ import annotations

import argparse
import dataclasses
import json
import signal
import sys
from pathlib import Path
from types import FrameType
from typing import Any

import torch

from phalanx_train import checkpoint
from phalanx_train.book import BookSettings, engine_openings, make_book
from phalanx_train.config import RunConfig, describe, preset, presets
from phalanx_train.ladder import climb, crossover
from phalanx_train.model import AchillesNet, Board, device
from phalanx_train.registry import Registry, Run, write_atomically
from phalanx_train.run import Limits, Session, engine_module, load_weights


def parser() -> argparse.ArgumentParser:
    top = argparse.ArgumentParser(prog="phalanx-train", description="Achilles' training runs.")
    top.add_argument(
        "--home", type=Path, help="the home folder (default $PHALANX_HOME or ~/.phalanx)"
    )
    commands = top.add_subparsers(dest="command", required=True)

    def limits(command: argparse.ArgumentParser) -> None:
        command.add_argument("--games", type=int, help="pause after this many more games")
        command.add_argument("--hours", type=float, help="pause after this many hours")
        command.add_argument("--device", help="cpu, mps or cuda, for this session")

    def knobs(command: argparse.ArgumentParser) -> None:
        command.add_argument("--preset", default="baseline", help="a named set of knobs")
        command.add_argument(
            "--set", action="append", default=[], metavar="KNOB=VALUE", help="override a knob"
        )

    run = commands.add_parser("run", help="start a new run")
    knobs(run)
    run.add_argument("--name", help="a word to add to the run's name")
    run.add_argument(
        "--from",
        dest="from_run",
        metavar="RUN",
        help="start from this run's latest network, with a fresh optimizer and an empty window",
    )
    limits(run)
    resume = commands.add_parser("resume", help="go on with a run from its last checkpoint")
    resume.add_argument("run")
    limits(resume)
    stop = commands.add_parser("stop", help="ask a run in progress to checkpoint and stop")
    stop.add_argument("run")
    status = commands.add_parser("status", help="the runs, or one run's latest numbers")
    status.add_argument("run", nargs="?")
    register = commands.add_parser(
        "register", help="register a run's network as Achilles' next version"
    )
    register.add_argument("run")
    register.add_argument("--note", action="append", default=[])
    ladder = commands.add_parser(
        "ladder", help="a model against the Diogenes ladder, and its crossover"
    )
    ladder.add_argument("model")
    ladder.add_argument("--rungs", help="Diogenes' simulations, comma-separated")
    ladder.add_argument("--pairs", type=int)
    ladder.add_argument("--threads", type=int)
    ladder.add_argument("--device")
    ladder.add_argument(
        "--book", help="an opening book's name: each rung plays its pairs from each opening"
    )
    book = commands.add_parser(
        "book", help="make an opening book of balanced random openings (design-gumbel 9)"
    )
    book.add_argument("--name", required=True)
    book.add_argument("--run", help="the run whose network also judges the positions")
    book.add_argument("--rules", help="the ruleset, the run's or phalanx-v4")
    book.add_argument("--count", type=int, default=300, help="random openings drawn")
    book.add_argument("--plies", type=int, default=6, help="decisions in each opening")
    book.add_argument("--diogenes", type=int, default=30_000, help="Diogenes' simulations")
    book.add_argument("--window", type=float, default=0.2, help="balanced within this of 0")
    book.add_argument("--seed", type=int, default=1)
    book.add_argument("--threads", type=int, default=4)
    book.add_argument("--device")
    commands.add_parser("models", help="the registered models")
    commands.add_parser("presets", help="the named presets")
    config = commands.add_parser("config", help="print the configuration a run would get")
    knobs(config)
    return top


def interrupt_with(session: Session) -> None:
    """Ctrl-C asks the session to stop at the next chance; a second one quits at once."""

    def handler(_signum: int, _frame: FrameType | None) -> None:
        if session.interrupted:
            raise KeyboardInterrupt
        session.interrupted = True
        print("stopping at the next chance: Ctrl-C again to quit at once", file=sys.stderr)

    signal.signal(signal.SIGINT, handler)


def go(run: Run, args: argparse.Namespace, source: Run | None = None) -> int:
    on = torch.device(args.device) if args.device else None
    session = Session(run, on=on)
    if source is not None:
        counters = session.adopt(source)
        print(f"{run.id}: the network of {source.id} at step {counters.get('steps', 0)}")
    interrupt_with(session)
    print(f"{run.id}: on {session.device}, {session.counters['games']} games so far")
    ended = session.loop(Limits(games=args.games, hours=args.hours))
    print(
        f"{run.id}: {ended} after {session.counters['games']} games, {session.trainer.steps} steps"
    )
    return 0


def export_checkpoint(run: Run, path: Path) -> dict[str, Any]:
    """Writes the run's averaged network from its last checkpoint as a weights file: the
    counters."""
    state = checkpoint.load(run.checkpoints)
    if state is None:
        raise ValueError(f"{run.id} has no checkpoint yet")
    config = run.config()
    path.parent.mkdir(parents=True, exist_ok=True)
    torch.save(
        {
            "net": config.to_dict()["net"],
            "rules": config.rules,
            "state": state["trainer"]["average"],
        },
        path,
    )
    counters: dict[str, Any] = state["counters"]
    return counters


def main(argv: list[str] | None = None) -> int:
    args = parser().parse_args(argv)
    registry = Registry(args.home)
    if args.command == "presets":
        for name in presets():
            print(f"{name}: {describe(name)}")
        return 0
    if args.command == "config":
        print(preset(args.preset).with_overrides(args.set).to_json())
        return 0
    if args.command == "run":
        config = preset(args.preset).with_overrides(args.set)
        config.check()
        source = registry.run(args.from_run) if args.from_run else None
        run = registry.new_run(config, args.name)
        print(f"new run {run.id} in {run.path}")
        return go(run, args, source)
    if args.command == "resume":
        run = registry.run(args.run)
        run.clear_stop()
        return go(run, args)
    if args.command == "stop":
        registry.run(args.run).request_stop()
        print(f"{args.run} will checkpoint and stop at its next chance")
        return 0
    if args.command == "status":
        return status(registry, args.run)
    if args.command == "register":
        run = registry.run(args.run)
        temporary = run.checkpoints / "export.pt"
        counters = export_checkpoint(run, temporary)
        positions = int(run.state().get("positions", 0))
        card = registry.register(
            run,
            temporary,
            step=int(counters["steps"]),
            games=int(counters["games"]),
            positions=positions,
            notes=args.note,
        )
        temporary.unlink()
        print(f"registered {card.label} from {run.id} at step {card.step}")
        return 0
    if args.command == "ladder":
        return ladder(registry, args)
    if args.command == "book":
        return book(registry, args)
    if args.command == "models":
        for card in registry.cards():
            x = card.crossover
            place = (
                f"x = {x['x']:.0f} ({x['low']:.0f} to {x['high']:.0f})" if x else "no ladder yet"
            )
            print(f"{card.label}: {card.run}, step {card.step}, {card.games} games; {place}")
        return 0
    raise AssertionError(args.command)


def status(registry: Registry, run_id: str | None) -> int:
    if run_id is None:
        for run in registry.all_runs():
            state = run.state()
            stopping = " (stop asked)" if run.stop_requested() else ""
            print(
                f"{run.id}: {state.get('games', 0)} games, {state.get('steps', 0)} steps{stopping}"
            )
        return 0
    run = registry.run(run_id)
    print(json.dumps(run.state(), indent=2, sort_keys=True))
    for line in run.read_log()[-10:]:
        print(json.dumps(line, sort_keys=True))
    return 0


def book(registry: Registry, args: argparse.Namespace) -> int:
    """Makes an opening book (design-gumbel 9) and prints what it kept."""
    engine = engine_module()
    model = None
    run_id = None
    rules = args.rules or "phalanx-v4"
    extras = True
    on = device(args.device or "cpu")
    if args.run:
        run = registry.run(args.run)
        config = run.config()
        rules = args.rules or config.rules
        extras = config.net.extras
        state = checkpoint.load(run.checkpoints)
        if state is None:
            raise ValueError(f"{run.id} has no checkpoint to judge with")
        board = Board.from_engine(engine, rules)
        net = AchillesNet(config.net, board).to(on)
        net.load_state_dict(state["playing"])
        model, run_id = net, run.id
    settings = BookSettings(
        name=args.name,
        rules=rules,
        candidates=args.count,
        plies=args.plies,
        diogenes=args.diogenes,
        window=args.window,
        seed=args.seed,
        threads=args.threads,
    )
    made = make_book(engine, registry, settings, model, extras, on, run_id)
    print(
        f"book {made['name']}: kept {made['kept']} of {made['candidates']} openings "
        f"({made['awaiting_a_move']} awaited a move) within {made['window']} by "
        f"{'the network and ' if model else ''}Diogenes at {made['diogenes']:,}; "
        f"saved to {registry.book_path(made['name'])}"
    )
    for opening in made["openings"][:10]:
        print(f"  {opening['notation']}  net {opening['net']}  diogenes {opening['diogenes']}")
    return 0


def ladder(registry: Registry, args: argparse.Namespace) -> int:
    card = registry.card(args.model)
    config = RunConfig.from_dict(card.config)
    if args.rungs:
        config.ladder.rungs = [int(r) for r in args.rungs.split(",")]
    if args.pairs:
        config.ladder.pairs = args.pairs
    if args.threads:
        config.ladder.threads = args.threads
    if args.book:
        config.ladder.book = args.book
    config.check()
    engine = engine_module()
    on = device(args.device or config.train.device)
    model: AchillesNet = load_weights(registry.root / card.weights, engine, on)
    openings = engine_openings(registry.book(config.ladder.book)) if config.ladder.book else []
    rungs = climb(engine, model, config, on, lambda: False, openings)
    fit = crossover(rungs)
    for rung in rungs:
        rung["book"] = config.ladder.book or None
    card.ladder = rungs
    card.crossover = dataclasses.asdict(fit) if fit else None
    registry.update(card)
    record = registry.runs / card.run / "ladder" / f"{card.version}.json"
    write_atomically(record, json.dumps({"rungs": rungs, "crossover": card.crossover}, indent=2))
    for rung in rungs:
        wins, draws, losses = rung["results"]
        print(
            f"Diogenes at {rung['simulations']}: {wins}-{draws}-{losses}, score {rung['score']:.3f}"
        )
    print(
        f"{card.label}: crossover x = {fit.x:.0f} ({fit.low:.0f} to {fit.high:.0f})"
        if fit
        else "no crossover"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
