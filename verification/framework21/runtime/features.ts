import { Module as Define } from '@nestjs/common';
import { Billing as BillingController, Users } from './controllers';
@Define({controllers:[BillingController]}) export class BillingModule {}
@Define({controllers:[Users]}) export class UserModule {}
