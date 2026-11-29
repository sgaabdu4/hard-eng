import resource

import main


def cpu_seconds() -> float:
    usage = resource.getrusage(resource.RUSAGE_SELF)
    return usage.ru_utime + usage.ru_stime


def test_greeting_builds_100k_messages_within_budget() -> None:
    main.greeting("warmup")
    before = cpu_seconds()
    for index in range(100_000):
        main.greeting(str(index))
    assert cpu_seconds() - before < 1.0
