<?php
namespace App\Providers;
use App\Events\LibraryChanged;
use App\Listeners\PruneLibrary;
class EventServiceProvider {
    protected $listen = [
        LibraryChanged::class => [
            PruneLibrary::class,
        ],
    ];
}
