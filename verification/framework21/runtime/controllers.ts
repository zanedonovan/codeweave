import { Controller, Get } from '@nestjs/common';
@Controller('v1') export class Billing { @Get('quote') quote() { return 'quote'; } }
@Controller('users') export class Users { @Get(':id') lookup() { return 'user'; } }
