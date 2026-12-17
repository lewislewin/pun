<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;
use Money\Money;

/**
 * @property Money $balance
 * @property list<Money>|null $history
 */
class Wallet extends Model
{
    /** @return void */
    public function getBalanceAttribute($value)
    {
    }

    public function getHistoryAttribute($value)
    {
        return $value;
    }

    public function inside(): void
    {
        \PHPStan\dumpType($this->balance);
        \PHPStan\dumpType($this->history);
    }
}

function outside(Wallet $wallet): void
{
    \PHPStan\dumpType($wallet->balance);
    \PHPStan\dumpType($wallet->history);
}

/**
 * @property \Illuminate\Support\Collection<int, Money>|Money[]|null $entries
 */
class Ledger extends Model
{
    public function getEntriesAttribute($value)
    {
        return $value;
    }

    public function inside(): void
    {
        \PHPStan\dumpType($this->entries);
    }
}
