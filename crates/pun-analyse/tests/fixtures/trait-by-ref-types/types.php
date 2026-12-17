<?php

namespace TraitByRefTypes;

class Middleware
{
    /** @param array<int, string>|\ArrayAccess<int, string> $container */
    public static function history(&$container): void {}
}

trait RecordsHistory
{
    protected function record(array &$history = []): void
    {
        Middleware::history($history);
    }
}

class First
{
    use RecordsHistory;
}

class Second
{
    use RecordsHistory;
}
